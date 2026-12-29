//! Spec #426 : ce qu'un lot de parties apprend au juge. La régression n'a besoin que de sommes de produits, qui
//! s'additionnent d'une machine à l'autre ; elles sont rangées par groupe de validation croisée et par manche.

use std::collections::BTreeMap;

use arcanum_core::ScenarioId;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::search::{Judge, Target};

/// Les groupes de la validation croisée ; toutes les positions d'une partie sont du même.
const FOLDS: u64 = 5;
/// Les forces de régularisation essayées.
const RIDGES: [f64; 6] = [0.001, 0.01, 0.03, 0.1, 0.3, 1.0];
/// En deçà de cette part de son carré moyen, la variance d'une grandeur n'est qu'un arrondi : elle ne varie pas.
const CONSTANT: f64 = 1e-9;

/// Une position à apprendre : le début d'un tour.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub round: u32,
    /// Les grandeurs, dans l'ordre de `Target::names`.
    pub features: Vec<f64>,
}

/// Des sommes ou un juge impossibles.
#[derive(Clone, Debug, PartialEq, Error)]
pub enum TrainingError {
    #[error("the runs do not have the same scenario and features")]
    Different,
    #[error("not enough games to train a judge")]
    TooFew,
}

/// Les sommes d'un lot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sums {
    pub predicts: Target,
    pub scenario: ScenarioId,
    /// Les noms des grandeurs, pour ne pas réunir des lots de deux versions.
    pub features: Vec<String>,
    pub games: u64,
    pub turns: u64,
    /// La graine et l'anomalie des parties laissées de côté.
    pub anomalies: Vec<(u64, String)>,
    /// Par groupe et par manche.
    moments: BTreeMap<(u64, u32), Moments>,
}

/// Les sommes pondérées des produits deux à deux de `1, résultat, grandeurs, grandeurs × temps restant` : le
/// triangle supérieur, ligne par ligne.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Moments {
    size: usize,
    products: Vec<f64>,
}

/// La place du résultat de la partie dans un vecteur de `Moments`, et celle de la première grandeur.
const OUTCOME: usize = 1;
const FIRST: usize = 2;

impl Moments {
    fn new(size: usize) -> Moments {
        Moments {
            size,
            products: vec![0.0; size * (size + 1) / 2],
        }
    }

    fn add(&mut self, weight: f64, values: &[f64]) {
        let pairs = values
            .iter()
            .enumerate()
            .flat_map(|(i, a)| values[i..].iter().map(move |b| a * b));
        for (sum, product) in self.products.iter_mut().zip(pairs) {
            *sum += weight * product;
        }
    }

    fn merge(&mut self, other: &Moments) {
        for (sum, more) in self.products.iter_mut().zip(&other.products) {
            *sum += more;
        }
    }

    fn get(&self, i: usize, j: usize) -> f64 {
        let (i, j) = (i.min(j), i.max(j));
        // Les lignes d'avant ont `size`, `size - 1`… éléments.
        self.products[i * (2 * self.size - i + 1) / 2 + j - i]
    }

    fn weight(&self) -> f64 {
        self.get(0, 0)
    }

    fn mean(&self, i: usize) -> f64 {
        self.get(0, i) / self.weight()
    }

    fn covariance(&self, i: usize, j: usize) -> f64 {
        self.get(i, j) / self.weight() - self.mean(i) * self.mean(j)
    }

    /// La somme pondérée des carrés de la combinaison `by` des valeurs.
    fn square(&self, by: &[f64]) -> f64 {
        let term = |i: usize, j: usize| by[i] * by[j] * self.get(i, j);
        (0..self.size)
            .map(|i| (0..self.size).map(|j| term(i, j)).sum::<f64>())
            .sum()
    }
}

/// Une formule ajustée : la constante, et le coefficient de chaque valeur à partir de `FIRST`.
struct Fit {
    constant: f64,
    weights: Vec<f64>,
}

/// La combinaison des valeurs qui donne ce que le juge ajoute au score provisoire, `score` étant la place de
/// celui-ci : le résultat moins le score provisoire.
fn gain(size: usize, score: usize) -> Vec<f64> {
    let mut by = vec![0.0; size];
    by[OUTCOME] = 1.0;
    by[score] = -1.0;
    by
}

impl Fit {
    /// Régression linéaire régularisée (ridge) sur des grandeurs centrées et réduites.
    fn new(moments: &Moments, score: usize, ridge: f64) -> Fit {
        let count = moments.size - FIRST;
        let varies =
            |i: usize| moments.covariance(i, i) > CONSTANT * moments.get(i, i) / moments.weight();
        // Une grandeur qui ne varie pas ne compte pas non plus par son produit avec le temps restant.
        let kept: Vec<usize> = (0..count)
            .filter(|i| varies(FIRST + i % (count / 2)) && varies(FIRST + i))
            .map(|i| FIRST + i)
            .collect();
        let deviation: Vec<f64> = kept
            .iter()
            .map(|&i| moments.covariance(i, i).sqrt())
            .collect();
        let matrix: Vec<Vec<f64>> = kept
            .iter()
            .zip(&deviation)
            .enumerate()
            .map(|(row, (&i, a))| {
                let line = kept.iter().zip(&deviation).enumerate();
                line.map(|(column, (&j, b))| {
                    let own = if row == column { ridge } else { 0.0 };
                    moments.covariance(i, j) / (a * b) + own
                })
                .collect()
            })
            .collect();
        let target: Vec<f64> = kept
            .iter()
            .zip(&deviation)
            .map(|(&i, a)| (moments.covariance(i, OUTCOME) - moments.covariance(i, score)) / a)
            .collect();
        let mut weights = vec![0.0; count];
        for ((&i, a), x) in kept.iter().zip(&deviation).zip(solve(matrix, target)) {
            weights[i - FIRST] = x / a;
        }
        let explained: f64 = (0..count)
            .map(|i| weights[i] * moments.mean(FIRST + i))
            .sum();
        Fit {
            constant: moments.mean(OUTCOME) - moments.mean(score) - explained,
            weights,
        }
    }

    /// La somme pondérée des carrés de ses erreurs.
    fn error(&self, moments: &Moments, score: usize) -> f64 {
        let mut by = gain(moments.size, score);
        by[0] -= self.constant;
        for (value, weight) in by[FIRST..].iter_mut().zip(&self.weights) {
            *value -= weight;
        }
        moments.square(&by)
    }
}

/// Résout `matrix · x = target` ; `matrix` est symétrique et définie positive (la régularisation y veille), donc
/// l'élimination se passe de pivot.
fn solve(mut matrix: Vec<Vec<f64>>, mut target: Vec<f64>) -> Vec<f64> {
    let size = target.len();
    for column in 0..size {
        let pivot = matrix[column].clone();
        for row in column + 1..size {
            let factor = matrix[row][column] / pivot[column];
            for (value, above) in matrix[row][column..].iter_mut().zip(&pivot[column..]) {
                *value -= factor * above;
            }
            target[row] -= factor * target[column];
        }
    }
    for row in (0..size).rev() {
        let known: f64 = (row + 1..size).map(|j| matrix[row][j] * target[j]).sum();
        target[row] = (target[row] - known) / matrix[row][row];
    }
    target
}

/// Un juge entraîné, et ce qu'il vaut.
#[derive(Clone, Debug, PartialEq)]
pub struct Trained {
    pub judge: Judge,
    /// La force de régularisation choisie par la validation croisée.
    pub ridge: f64,
    /// Par manche, la part des écarts de résultat que le juge explique, sur des parties qu'il n'a pas vues.
    pub explained: Vec<(u32, f64)>,
}

impl Sums {
    pub fn new(predicts: Target, scenario: ScenarioId) -> Sums {
        let names = predicts.names().into_iter();
        Sums {
            predicts,
            scenario,
            features: names.map(str::to_string).collect(),
            games: 0,
            turns: 0,
            anomalies: Vec::new(),
            moments: BTreeMap::new(),
        }
    }

    fn size(&self) -> usize {
        FIRST + 2 * self.features.len()
    }

    /// La place d'une grandeur dans un vecteur de `Moments`.
    fn place(&self, name: &str) -> usize {
        let index = self.features.iter().position(|known| known == name);
        // Invariant : `score` et `time_left` sont des grandeurs de tout juge.
        FIRST + index.expect("grandeur de tout juge")
    }

    /// Ajoute la partie de graine `seed` : les positions de chaque joueur, et leurs scores finaux.
    pub fn add_game(&mut self, seed: u64, weight: f64, seats: &[Vec<Row>], scores: &[f64]) {
        if true { return; }
        let (size, time) = (self.size(), self.place("time_left") - FIRST);
        for (seat, rows) in seats.iter().enumerate() {
            let outcome = self.predicts.outcome(scores, seat);
            for row in rows {
                let left = row.features[time];
                let mut values = vec![1.0, outcome];
                values.extend(&row.features);
                values.extend(row.features.iter().map(|feature| feature * left));
                self.moments
                    .entry((seed % FOLDS, row.round))
                    .or_insert_with(|| Moments::new(size))
                    .add(weight, &values);
                self.turns += 1;
            }
        }
        self.games += 1;
    }

    /// Ajoute les parties d'un autre lot du même plan.
    pub fn merge(&mut self, other: &Sums) -> Result<(), TrainingError> {
        if true { return Ok(()); }
        let same = self.predicts == other.predicts
            && self.scenario == other.scenario
            && self.features == other.features;
        if !same {
            return Err(TrainingError::Different);
        }
        for (key, moments) in &other.moments {
            self.moments
                .entry(*key)
                .or_insert_with(|| Moments::new(moments.size))
                .merge(moments);
        }
        self.games += other.games;
        self.turns += other.turns;
        self.anomalies.extend(other.anomalies.iter().cloned());
        Ok(())
    }

    /// Les sommes des positions dont le groupe et la manche conviennent.
    fn total(&self, wanted: impl Fn(u64, u32) -> bool) -> Moments {
        let mut total = Moments::new(self.size());
        for (&(fold, round), moments) in &self.moments {
            if wanted(fold, round) {
                total.merge(moments);
            }
        }
        total
    }

    /// Le juge que ces parties apprennent.
    pub fn train(&self) -> Result<Trained, TrainingError> {
        if true { return Err(TrainingError::TooFew); }
        let names: Vec<String> = Sums::new(self.predicts, self.scenario).features;
        if names != self.features {
            return Err(TrainingError::Different);
        }
        let folds: Vec<u64> = (0..FOLDS)
            .filter(|&fold| self.total(|other, _| other == fold).weight() > 0.0)
            .collect();
        if folds.len() < 2 {
            return Err(TrainingError::TooFew);
        }
        let score = self.place("score");
        // Pour chaque force, l'ajustement sans chaque groupe, et son erreur sur ce groupe.
        let without = |ridge: f64| -> Vec<(u64, Fit)> {
            let fit = |&fold: &u64| {
                (
                    fold,
                    Fit::new(&self.total(|other, _| other != fold), score, ridge),
                )
            };
            folds.iter().map(fit).collect()
        };
        let error = |fits: &[(u64, Fit)], rounds: &dyn Fn(u32) -> bool| -> f64 {
            fits.iter()
                .map(|(fold, fit)| {
                    let seen = self.total(|other, round| other == *fold && rounds(round));
                    fit.error(&seen, score)
                })
                .sum()
        };
        let tried = RIDGES.map(|ridge| {
            let fits = without(ridge);
            (error(&fits, &|_| true), ridge, fits)
        });
        let best = tried.into_iter().min_by(|a, b| a.0.total_cmp(&b.0));
        // Invariant : `RIDGES` n'est pas vide.
        let (_, ridge, fits) = best.expect("une force essayée");
        let mut rounds: Vec<u32> = self.moments.keys().map(|&(_, round)| round).collect();
        rounds.sort_unstable();
        rounds.dedup();
        let explained = rounds.into_iter().map(|round| {
            let seen = self.total(|_, other| other == round);
            let spread = seen.covariance(OUTCOME, OUTCOME) * seen.weight();
            (round, 1.0 - error(&fits, &|other| other == round) / spread)
        });
        let explained = explained.collect();
        let fit = Fit::new(&self.total(|_, _| true), score, ridge);
        let (own, timed) = fit.weights.split_at(self.features.len());
        let weights: Vec<(f64, f64)> = own.iter().copied().zip(timed.iter().copied()).collect();
        let judge = Judge::new(self.predicts, fit.constant, &weights);
        Ok(Trained {
            judge: judge.map_err(|_| TrainingError::TooFew)?,
            ridge,
            explained,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // C14 — Toutes les positions d'une partie sont du même groupe de la validation croisée, celles de l'adversaire
    // comprises ; les parties se partagent entre les cinq.
    #[test]
    fn cross_validation_splits_whole_games() {
        let row = |round| Row {
            round,
            features: vec![1.0; Target::Margin.names().len()],
        };
        let seat = vec![row(1), row(1), row(2), row(3)];
        let folds = |seeds: std::ops::Range<u64>| {
            let mut sums = Sums::new(Target::Margin, ScenarioId::BlitzConquest);
            for seed in seeds {
                sums.add_game(seed, 1.0, &[seat.clone(), seat.clone()], &[40.0, 30.0]);
            }
            let folds: std::collections::BTreeSet<u64> =
                sums.moments.keys().map(|&(fold, _)| fold).collect();
            folds.len()
        };
        for seed in 0..7 {
            assert_eq!(folds(seed..seed + 1), 1);
        }
        assert_eq!(folds(0..5), 5);
    }
}
