//! Maquette #304 : réglage des poids par auto-jeu (SPSA) en Conquête éclair à deux.
//! `cargo run --release -p arcanum-players --bin reglage -- --minutes 60 --seed 1 --mode duel|groupe
//!  [--out reglage-1.ron] [--threads 4] [--planner rapide|normal] [--from poids.json]`
//! Puis `reglage --moyenne a.json b.json…` : la moyenne des poids de plusieurs réglages, en RON.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use arcanum_core::{AiLevel, ScenarioId};
use arcanum_players::arena::{ArenaConfig, GameOutcome, SeatParams, SeatSpec, run_many};
use arcanum_players::heuristic::AiParams;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Les poids réglés ; `note.score` reste l'unité.
const TUNED: [&str; 27] = [
    "goals.cities",
    "goals.city_reward",
    "goals.exploration",
    "goals.combat",
    "goals.recruitment",
    "goals.runner_up",
    "goals.reach",
    "goals.urgency",
    "goals.deck_share",
    "note.level_progress",
    "note.skill",
    "note.skill_value",
    "note.cards",
    "note.wound_in_hand",
    "note.units",
    "note.crystals",
    "note.reputation",
    "note.round_reserve",
    "note.opponents",
    "note.duel_opportunity",
    "note.expected_wound",
    "note.card_values.advanced_action",
    "note.card_values.spell",
    "note.card_values.artifact",
    "frontier.tile",
    "frontier.cards",
    "frontier.combat",
];

/// Écart essayé, en logarithme : chaque poids est multiplié ou divisé par e^C.
const C: f64 = 0.25;
const DIRECTIONS: usize = 6;

fn normal(rapid: bool) -> AiParams {
    let mut params = AiParams::embedded(AiLevel::Normal).expect("Normal");
    if rapid {
        params.planner.beam_width = 4;
        params.planner.combat_beam_width = 16;
        params.planner.max_nodes = 1000;
    }
    params
}

fn at(base: &AiParams, x: &[f64]) -> AiParams {
    let mut params = base.clone();
    for (name, x) in TUNED.iter().zip(x) {
        let weight = params.weight_mut(name).expect("poids connu");
        *weight *= x.exp();
        if matches!(*name, "goals.runner_up" | "goals.deck_share") {
            *weight = weight.min(1.0);
        }
    }
    params
}

/// Le groupe d'adversaires : Normal et quatre variantes de caractère.
fn pool(base: &AiParams) -> Vec<AiParams> {
    let variants: [&[(&str, f64)]; 5] = [
        &[],
        &[("goals.city_reward", 4.0), ("note.expected_wound", 0.5)],
        &[("goals.exploration", 2.5)],
        &[("note.expected_wound", 0.4)],
        &[("goals.recruitment", 3.0)],
    ];
    variants
        .iter()
        .map(|changes| {
            let mut params = base.clone();
            for (name, factor) in *changes {
                *params.weight_mut(name).expect("poids connu") *= factor;
            }
            params
        })
        .collect()
}

fn config(first: &AiParams, second: &AiParams, seed: u64) -> ArenaConfig {
    let seat = |params: &AiParams| {
        Some(SeatParams {
            path: PathBuf::new(),
            params: params.clone(),
        })
    };
    let mut config = ArenaConfig::new(
        ScenarioId::BlitzConquest,
        vec![SeatSpec::Level(AiLevel::Normal); 2],
    );
    config.seed = seed;
    config.params = vec![seat(first), seat(second)];
    config
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.first().is_some_and(|arg| arg == "--moyenne") {
        let runs: Vec<BTreeMap<String, f64>> = argv[1..]
            .iter()
            .map(|file| {
                let text = std::fs::read_to_string(file).expect("lisible");
                serde_json::from_str(&text).expect("JSON")
            })
            .collect();
        for name in TUNED {
            let logs: Vec<f64> = runs.iter().map(|run| run[name].abs().ln()).collect();
            let mean = logs.iter().sum::<f64>() / logs.len() as f64;
            println!("\"{name}\": {:.3},", mean.exp() * runs[0][name].signum());
        }
        return;
    }
    let option = |name: &str, default: &str| {
        argv.iter()
            .position(|arg| arg == name)
            .and_then(|at| argv.get(at + 1))
            .map_or(default.to_string(), String::clone)
    };
    let minutes: f64 = option("--minutes", "1").parse().expect("minutes");
    let seed: u64 = option("--seed", "1").parse().expect("graine");
    let threads: usize = option("--threads", "4").parse().expect("fils");
    let gain: f64 = option("--gain", "0.02").parse().expect("pas");
    let duel = option("--mode", "duel") == "duel";
    let out = option("--out", "reglage.json");
    let mut base = normal(option("--planner", "rapide") == "rapide");
    let pool = pool(&base);
    // `--from poids.json` : repart de ces poids ; le groupe d'adversaires reste celui de Normal.
    let from = option("--from", "");
    if !from.is_empty() {
        let text = std::fs::read_to_string(from).expect("lisible");
        let weights: BTreeMap<String, f64> = serde_json::from_str(&text).expect("JSON");
        for (name, value) in weights {
            *base.weight_mut(&name).expect("poids connu") = value;
        }
    }
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut x = vec![0.0f64; TUNED.len()];
    let mut average = vec![0.0f64; TUNED.len()];
    let mut averaged = 0.0;
    let (mut games, mut iteration, mut odd) = (0u64, 0u64, 0u64);
    // Graines du réglage : au-dessus d'un milliard, jamais celles des mesures.
    let mut next_seed = 1_000_000_000 + seed * 10_000_000;
    let start = Instant::now();
    let limit = Duration::from_secs_f64(minutes * 60.0);
    while start.elapsed() < limit {
        let mut configs = Vec::new();
        let mut deltas = Vec::new();
        for _ in 0..DIRECTIONS {
            let delta: Vec<f64> = x
                .iter()
                .map(|_| if rng.random::<bool>() { 1.0 } else { -1.0 })
                .collect();
            let side = |sign: f64| {
                let moved: Vec<f64> = x
                    .iter()
                    .zip(&delta)
                    .map(|(x, d)| x + sign * C * d)
                    .collect();
                at(&base, &moved)
            };
            let (plus, minus) = (side(1.0), side(-1.0));
            if duel {
                configs.push(config(&plus, &minus, next_seed));
                configs.push(config(&minus, &plus, next_seed));
            } else {
                let other = &pool[rng.random_range(0..pool.len())];
                configs.push(config(&plus, other, next_seed));
                configs.push(config(other, &plus, next_seed));
                configs.push(config(&minus, other, next_seed));
                configs.push(config(other, &minus, next_seed));
            }
            next_seed += 1;
            deltas.push(delta);
        }
        let reports = run_many(&configs, threads);
        games += configs.len() as u64;
        // Le gain du premier siège : moitié victoire, moitié écart de score adouci.
        let first: Vec<f64> = reports
            .iter()
            .map(|report| {
                let Some(game) = report
                    .games
                    .first()
                    .filter(|game| game.outcome == GameOutcome::Finished)
                else {
                    odd += 1;
                    return 0.0;
                };
                let score = |seat: usize| game.seats[seat].score.unwrap_or(0) as f64;
                let gap = score(0) - score(1);
                0.5 * gap
                    .partial_cmp(&0.0)
                    .map_or(0.0, |order| f64::from(order as i8))
                    + 0.5 * (gap / 25.0).tanh()
            })
            .collect();
        let step = gain / (1.0 + iteration as f64 / 400.0).powf(0.6);
        for (index, delta) in deltas.iter().enumerate() {
            let better = if duel {
                (first[2 * index] - first[2 * index + 1]) / 2.0
            } else {
                let at = 4 * index;
                (first[at] - first[at + 1] - first[at + 2] + first[at + 3]) / 2.0
            };
            for (x, d) in x.iter_mut().zip(delta) {
                *x = (*x + step * better * d / (2.0 * C)).clamp(-2.5, 2.5);
            }
        }
        iteration += 1;
        // Moyenne de la seconde moitié du temps.
        if start.elapsed() > limit / 2 {
            averaged += 1.0;
            for (mean, x) in average.iter_mut().zip(&x) {
                *mean += (x - *mean) / averaged;
            }
        }
        if iteration % 20 == 0 {
            let norm = x.iter().map(|x| x * x).sum::<f64>().sqrt();
            println!(
                "{:.0} s, {games} parties, {odd} anomalies, distance {norm:.2}",
                start.elapsed().as_secs_f64()
            );
        }
    }
    let result = if averaged > 0.0 { average } else { x };
    let mut tuned = at(&base, &result);
    let weights: BTreeMap<&str, f64> = TUNED
        .iter()
        .map(|name| (*name, *tuned.weight_mut(name).expect("poids connu")))
        .collect();
    for (name, x) in TUNED.iter().zip(&result) {
        println!("{name}: x{:.2} = {:.3}", x.exp(), weights[name]);
    }
    println!("{games} parties, {odd} anomalies");
    std::fs::write(&out, serde_json::to_string(&weights).expect("JSON")).expect("écrit");
}
