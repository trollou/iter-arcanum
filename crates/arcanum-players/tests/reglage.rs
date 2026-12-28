//! Spec #304 : le réglage des poids par auto-jeu.

use std::collections::BTreeMap;

use arcanum_core::{AiLevel, ScenarioId};
use arcanum_players::arena::{ArenaConfig, game_config, run_many, series};
use arcanum_players::heuristic::{AiParams, AiParamsError};
use arcanum_players::tuning::{
    self, PlanError, Trial, Tuning, TuningPlan, Verdict, average, tune, verdict,
};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

const BLITZ: ScenarioId = ScenarioId::BlitzConquest;

fn normal() -> AiParams {
    AiParams::embedded(AiLevel::Normal).expect("paramètres de Normal")
}

/// Un plan aux parties courtes, qui règle `weights` à partir de `start`.
fn plan_of(weights: &str, start: &str, spread: &str) -> Result<TuningPlan, PlanError> {
    TuningPlan::from_ron(&format!(
        "(scenario: BlitzConquest, weights: [{weights}], start: {{{start}}}, spread: {spread}, \
         step: 0.02, planner: (horizon: Some(1), beam_width: 1, combat_beam_width: 1, \
         max_nodes: 5, noise: 0.0))"
    ))
}

fn plan(weights: &str) -> TuningPlan {
    plan_of(weights, "", "0.25").expect("plan valide")
}

fn weight(params: &AiParams, name: &str) -> f64 {
    *params.clone().weight_mut(name).expect("poids connu")
}

// --- Plan ---

// C1 — Un plan qui ne peut pas régler ce qu'il nomme est refusé, avec le nom en cause.
#[test]
fn invalid_tuning_plans_are_refused() {
    assert!(plan_of("\"note.units\"", "", "0.25").is_ok());
    let unknown = |name: &str| Err(PlanError::Params(AiParamsError::Unknown(name.into())));
    assert_eq!(plan_of("\"note.unit\"", "", "0.25"), unknown("note.unit"));
    assert_eq!(
        plan_of("\"note.units\"", "\"note.unit\": 1.0", "0.25"),
        unknown("note.unit")
    );
    assert_eq!(
        plan_of("\"note.units\", \"note.score\"", "", "0.25"),
        Err(PlanError::Unit)
    );
    // `note.tiles` vaut 0 chez Normal ; un départ non nul le rend réglable.
    assert_eq!(
        plan_of("\"note.tiles\"", "", "0.25"),
        Err(PlanError::Zero("note.tiles".into()))
    );
    assert!(plan_of("\"note.tiles\"", "\"note.tiles\": 2.0", "0.25").is_ok());
    for spread in ["0.0", "-0.1", "inf", "NaN"] {
        assert!(
            matches!(
                plan_of("\"note.units\"", "", spread),
                Err(PlanError::NotPositive("spread", _))
            ),
            "{spread}"
        );
    }
    let text = "(scenario: BlitzConquest, weights: [], spread: 0.25, step: 0.0, planner: (horizon: None, \
                beam_width: 1, combat_beam_width: 1, max_nodes: 5, noise: 0.0))";
    assert_eq!(
        TuningPlan::from_ron(text),
        Err(PlanError::NotPositive("step", 0.0))
    );
    assert!(matches!(
        TuningPlan::from_ron("(games: 3)"),
        Err(PlanError::Ron(_))
    ));
}

// C1 — Le plan du dépôt est valide.
#[test]
fn repository_tuning_plan_is_valid() {
    let file =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/reglage/duel.ron");
    let plan = TuningPlan::load(&file).expect("plan du dépôt");
    assert_eq!((plan.scenario, plan.weights.len()), (BLITZ, 27));
    // Les parties se jouent avec le planificateur réduit du plan.
    assert_eq!(plan.base().expect("départ").planner, plan.planner);
    assert_ne!(plan.planner, normal().planner);
}

// --- Réglage ---

// C2 — Le nombre de fils de calcul ne change pas les poids réglés.
#[test]
fn tuning_does_not_depend_on_threads() {
    let plan = plan("\"goals.exploration\", \"note.units\"");
    let run = |threads| {
        let judge = |trials: &[Trial]| tuning::play(plan.scenario, trials, threads);
        tune(&plan, 8, 1, judge, |_| {})
    };
    let one = run(1);
    assert_eq!(one, run(4));
    assert_eq!(one.games, 8);
    assert!(one.anomalies.is_empty(), "{:?}", one.anomalies);
    assert_ne!(one.weights["note.units"], weight(&normal(), "note.units"));
}

/// À quel point `params` est loin d'un optimum où `goals.cities` vaut 2,5 et `note.units` 1,2.
fn distance(params: &AiParams) -> f64 {
    [("goals.cities", 2.5f64), ("note.units", 1.2)]
        .iter()
        .map(|(name, best)| (weight(params, name) / best).ln().powi(2))
        .sum()
}

// C3 — La meilleure variante gagne plus souvent, pas toujours : les poids qui comptent se rapprochent de
// l'optimum.
#[test]
fn tuning_moves_towards_a_known_optimum() {
    let plan = plan("\"goals.cities\", \"note.units\", \"note.crystals\"");
    let mut luck = ChaCha8Rng::seed_from_u64(9);
    let judge = |trials: &[Trial]| {
        let duel = |trial: &Trial| -> Verdict {
            let better = distance(&trial.minus) - distance(&trial.plus);
            let chance = 1.0 / (1.0 + (-better).exp());
            Ok(if luck.random::<f64>() < chance {
                1.0
            } else {
                -1.0
            })
        };
        trials.iter().map(duel).collect()
    };
    let result = tune(&plan, 12_000, 1, judge, |_| {});
    let tuned = normal().with_weights(&result.weights).expect("valides");
    let (cities, units) = (weight(&tuned, "goals.cities"), weight(&tuned, "note.units"));
    assert!((1.8..3.4).contains(&cities), "{cities}");
    assert!((0.9..1.7).contains(&units), "{units}");
}

// C4 — Un poids garde son signe, et une part reste entre 0 et 1, si loin que le réglage la pousse.
#[test]
fn tuned_weights_stay_valid() {
    let names = "\"goals.runner_up\", \"goals.deck_share\", \"note.wound_in_hand\", \"note.units\"";
    let plan = plan(names);
    // Le plus grand `runner_up`, `deck_share` et `units` l'emportent toujours.
    let judge = |trials: &[Trial]| {
        let sum = |params: &AiParams| {
            ["goals.runner_up", "goals.deck_share", "note.units"]
                .map(|name| weight(params, name).ln())
                .iter()
                .sum::<f64>()
        };
        let gain = |trial: &Trial| (sum(&trial.plus) - sum(&trial.minus)).signum();
        for trial in trials {
            for variant in [&trial.plus, &trial.minus] {
                assert_eq!(variant.validate(), Ok(()));
            }
        }
        trials.iter().map(|trial| Ok(gain(trial))).collect()
    };
    let result = tune(&plan, 20_000, 1, judge, |_| {});
    let tuned = normal().with_weights(&result.weights).expect("valides");
    assert_eq!(result.weights["goals.runner_up"], 1.0);
    // `note.units` part de 3 et ne dépasse pas douze fois son départ.
    assert!((30.0..37.0).contains(&result.weights["note.units"]));
    assert!(weight(&tuned, "note.wound_in_hand") < 0.0);
}

// Modèle, « Résultat » — Le résultat est la moyenne des poids de la seconde moitié ; le pas décroît.
#[test]
fn result_averages_the_second_half() {
    let plan = plan("\"note.units\"");
    // Le centre des variantes à chaque fournée, en logarithme : où en est le réglage.
    let mut centers: Vec<f64> = Vec::new();
    let judge = |trials: &[Trial]| {
        let units = |params: &AiParams| weight(params, "note.units").ln();
        centers.push((units(&trials[0].plus) + units(&trials[0].minus)) / 2.0);
        let up = |trial: &Trial| 0.01 * (units(&trial.plus) - units(&trial.minus)).signum();
        trials.iter().map(|trial| Ok(up(trial))).collect()
    };
    let result = tune(&plan, 1_200, 1, judge, |_| {});
    assert_eq!(centers.len(), 100);
    // Le centre après la dernière fournée n'est vu d'aucun essai : 49 sur 50.
    let half = centers[51..].iter().sum::<f64>() / 49.0;
    let found = result.weights["note.units"].ln();
    let step = centers[99] - centers[98];
    assert!((found - half).abs() < step, "{found} au lieu de {half}");
    assert!(step > 0.0 && step < 0.95 * (centers[1] - centers[0]));
}

fn trial() -> Trial {
    let units = |value| {
        let changes = BTreeMap::from([("note.units".to_string(), value)]);
        normal().with_weights(&changes).expect("valide")
    };
    Trial {
        seed: 1_000_000_003,
        plus: units(4.0),
        minus: units(2.0),
    }
}

/// Les poids `note.units` de chaque siège d'une partie.
fn units_of(config: &ArenaConfig) -> Vec<f64> {
    let seats = config.params.iter().flatten();
    seats.map(|seat| seat.params.note.units).collect()
}

// C5 — Les variantes échangent leurs places sur la même graine : mêmes héros par place.
#[test]
fn variants_swap_seats() {
    let [first, second] = trial().games(BLITZ);
    assert_eq!(units_of(&first), [4.0, 2.0]);
    assert_eq!(units_of(&second), [2.0, 4.0]);
    assert_eq!((first.seed, second.seed), (1_000_000_003, 1_000_000_003));
    assert_eq!((first.games, second.games), (1, 1));
    let heroes = |config| game_config(config, 0).heroes;
    assert_eq!(heroes(&first), heroes(&second));
}

// Hors périmètre (« L'outil le permet, avec un autre plan ») — Sans adversaire, chaque variante joue la
// graine de son côté, en équipe avec elle-même.
#[test]
fn variants_play_apart_without_opponent() {
    let [first, second] = trial().games(ScenarioId::SoloConquest);
    assert_eq!(
        (units_of(&first), units_of(&second)),
        (vec![4.0], vec![2.0])
    );
    let [first, second] = trial().games(ScenarioId::BlitzCooperation);
    assert_eq!(units_of(&first), [4.0, 4.0]);
    assert_eq!(units_of(&second), [2.0, 2.0]);
}

/// Les rapports de deux parties aux issues données : par siège, victoire et score.
fn reports(games: [&[(bool, i64)]; 2]) -> Vec<arcanum_players::arena::ArenaReport> {
    let mut config = ArenaConfig::new(
        BLITZ,
        vec![arcanum_players::arena::SeatSpec::Level(AiLevel::Random); 2],
    );
    config.max_decisions = 1;
    let played = run_many(&[config.clone(), config], 1);
    played
        .into_iter()
        .zip(games)
        .map(|(mut report, seats)| {
            let game = &mut report.games[0];
            game.outcome = arcanum_players::arena::GameOutcome::Finished;
            game.seats.truncate(seats.len());
            for (seat, &(won, score)) in game.seats.iter_mut().zip(seats) {
                (seat.won, seat.score) = (Some(won), Some(score));
            }
            report
        })
        .collect()
}

const WON: (bool, i64) = (true, 60);
const LOST: (bool, i64) = (false, 35);
const SHARED: (bool, i64) = (true, 40);

// Modèle — Le gain compte pour moitié la victoire, pour moitié l'écart de score adouci, sur les deux
// places.
#[test]
fn verdict_mixes_victory_and_score() {
    let close = |games, expected: f64| {
        let gain = verdict(BLITZ, &reports(games)).expect("deux parties finies");
        assert!(
            (gain - expected).abs() < 1e-9,
            "{gain} au lieu de {expected}"
        );
    };
    let soft = |gap: f64| 0.5 * (gap / 25.0).tanh();
    // `plus` gagne de 25 aux deux places.
    close([&[WON, LOST], &[LOST, WON]], 0.5 + soft(25.0));
    // Chaque variante gagne une fois, du même écart, à la première place.
    close([&[WON, LOST], &[WON, LOST]], 0.0);
    // Une victoire partagée ne compte que par l'écart de score, nul ici.
    close([&[SHARED, SHARED], &[LOST, WON]], 0.5 * (0.5 + soft(25.0)));
    // Seule, la variante `plus` prend les cités et marque 25 de plus.
    let alone = verdict(ScenarioId::SoloConquest, &reports([&[WON], &[LOST]]));
    let expected = 0.5 + soft(25.0);
    assert!((alone.expect("finies") - expected).abs() < 1e-9);
}

// C6 — Une partie qui finit par une anomalie ne fait bouger aucun poids ; sa graine est notée.
#[test]
fn anomalous_games_do_not_move_weights() {
    let mut games = trial().games(BLITZ);
    for game in &mut games {
        game.max_decisions = 1;
    }
    let refused = verdict(BLITZ, &run_many(&games, 1));
    assert!(refused.is_err(), "{refused:?}");

    let plan = plan("\"note.units\"");
    let mut seeds = Vec::new();
    let judge = |trials: &[Trial]| {
        seeds.extend(trials.iter().map(|trial| trial.seed));
        trials.iter().map(|_| Err("DecisionCap".into())).collect()
    };
    let result = tune(&plan, 40, 2, judge, |_| {});
    assert_eq!(result.weights["note.units"], 3.0);
    let noted: Vec<u64> = result.anomalies.iter().map(|(seed, _)| *seed).collect();
    assert_eq!((noted.len(), &noted), (20, &seeds));
    assert_eq!(result.anomalies[0].1, "DecisionCap");
}

// Modèle, « Graines » — Celles du réglage commencent à un milliard et ne se répètent pas, d'une machine à
// l'autre non plus.
#[test]
fn tuning_seeds_are_set_aside() {
    let plan = plan("\"note.units\"");
    let seeds = |seed| {
        let mut seeds = Vec::new();
        let judge = |trials: &[Trial]| {
            seeds.extend(trials.iter().map(|trial| trial.seed));
            vec![Ok(0.0); trials.len()]
        };
        tune(&plan, 100, seed, judge, |_| {});
        seeds
    };
    let mut all = [seeds(1), seeds(2)].concat();
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), 100);
    assert!(all[0] >= 1_000_000_000);
}

// Modèle, « Où » — Deux machines, de graines différentes, essaient des directions différentes.
#[test]
fn each_seed_tries_its_own_directions() {
    let plan = plan("\"note.units\"");
    let directions = |seed| {
        let mut tried = Vec::new();
        let judge = |trials: &[Trial]| {
            tried.extend(
                trials
                    .iter()
                    .map(|trial| weight(&trial.plus, "note.units") > 3.0),
            );
            vec![Ok(0.0); trials.len()]
        };
        tune(&plan, 200, seed, judge, |_| {});
        tried
    };
    assert_ne!(directions(1), directions(2));
}

// L1 — Les poids sont donnés à chaque dixième du réglage, le dernier étant le résultat.
#[test]
fn weights_are_saved_along_the_way() {
    let plan = plan("\"note.units\"");
    let mut saved: Vec<Tuning> = Vec::new();
    let judge = |trials: &[Trial]| vec![Ok(1.0); trials.len()];
    let result = tune(&plan, 1_200, 1, judge, |tuning| saved.push(tuning.clone()));
    assert_eq!(saved.len(), 10);
    assert_eq!(saved.last(), Some(&result));
    assert_eq!(saved[0].games, 120);
}

// --- Moyenne ---

fn tuned(weights: &[(&str, f64)]) -> Tuning {
    Tuning {
        games: 10,
        weights: weights.iter().map(|&(n, v)| (n.into(), v)).collect(),
        anomalies: Vec::new(),
    }
}

// C7 — La moyenne est géométrique, garde le signe et dit l'accord ; d'autres poids sont refusés.
#[test]
fn average_is_geometric() {
    let runs = [
        tuned(&[("a", 2.0), ("b", -1.0)]),
        tuned(&[("a", 8.0), ("b", -1.0)]),
    ];
    let mean = average(&runs).expect("mêmes poids");
    let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} au lieu de {b}");
    assert_eq!((mean[0].name.as_str(), mean[1].name.as_str()), ("a", "b"));
    close(mean[0].value, 4.0);
    close(mean[1].value, -1.0);
    // Écart type des logarithmes : ln 4 / √2.
    close(
        mean[0].spread.expect("deux réglages"),
        4f64.powf(0.5f64.sqrt()),
    );
    close(mean[1].spread.expect("deux réglages"), 1.0);
    assert_eq!(average(&runs[..1]).expect("un seul")[0].spread, None);
    let other = [tuned(&[("a", 2.0)]), tuned(&[("b", 2.0)])];
    assert!(average(&other).is_err());
    assert!(average(&[]).is_err());
}

// --- Exécutable ---

// C2, C7 — `tune` écrit les poids réglés, `--average` les relit.
#[test]
fn tune_writes_weights_that_average_reads() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("reglage-304");
    std::fs::create_dir_all(&dir).expect("dossier");
    let (plan, out) = (dir.join("plan.ron"), dir.join("out.ron"));
    let text = "(scenario: BlitzConquest, weights: [\"note.units\"], spread: 0.25, step: 0.02, \
                planner: (horizon: Some(1), beam_width: 1, combat_beam_width: 1, max_nodes: 5, noise: 0.0))";
    std::fs::write(&plan, text).expect("plan");
    let tune = |args: &[&std::ffi::OsStr]| {
        let run = std::process::Command::new(env!("CARGO_BIN_EXE_tune"))
            .args(args)
            .output();
        let run = run.expect("tune");
        (
            run.status.code(),
            String::from_utf8_lossy(&run.stdout).into_owned(),
            String::from_utf8_lossy(&run.stderr).into_owned(),
        )
    };
    let (code, _, error) = tune(&[
        "--plan".as_ref(),
        plan.as_ref(),
        "--games".as_ref(),
        "2".as_ref(),
        "--out".as_ref(),
        out.as_ref(),
    ]);
    assert_eq!(code, Some(0), "{error}");
    let (code, text, error) = tune(&["--average".as_ref(), out.as_ref()]);
    assert_eq!(code, Some(0), "{error}");
    assert!(text.contains("\"note.units\": "), "{text}");
    let missing = dir.join("missing.ron");
    let (code, _, error) = tune(&["--average".as_ref(), missing.as_ref()]);
    assert_eq!(code, Some(2));
    assert!(error.contains("missing.ron"), "{error}");
    let _ = std::fs::remove_dir_all(&dir);
}

// Les arguments de `tune`, et les refus qui les nomment.
#[test]
fn tune_arguments_are_read() {
    use tuning::args::{Command, parse};
    let read = |line: &str| {
        let args: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        parse(&args)
    };
    assert_eq!(
        read("--plan p.ron --games 12 --seed 3 --threads 2 --out o.ron"),
        Ok(Command::Tune {
            plan: "p.ron".into(),
            games: 12,
            seed: 3,
            threads: 2,
            out: "o.ron".into(),
        })
    );
    assert_eq!(
        read("--average a --average b"),
        Ok(Command::Average(vec!["a".into(), "b".into()]))
    );
    assert_eq!(read("--help"), Ok(Command::Help));
    for (line, expected) in [
        ("--games 12 --out o", "--plan"),
        ("--plan p --out o", "--games"),
        ("--plan p --games 12", "--out"),
        ("--plan p --games 0 --out o", "--games"),
        ("--plan p --games 2 --seed x --out o", "--seed"),
        ("--plan p --games 2 --out", "--out"),
        ("--average a --games 2", "--games"),
        ("--colour red", "--colour"),
    ] {
        let refused = read(line).expect_err(line);
        assert!(refused.contains(expected), "{line} : {refused}");
    }
}

// --- Séries de mesure ---

// C8 — Une série de mesure ne touche pas aux graines du réglage.
#[test]
fn series_refuse_tuning_seeds() {
    assert!(series::parse("a solo-conquest normal 999999990..999999999").is_ok());
    let refused = series::parse("a solo-conquest normal 999999990..1000000000");
    let message = refused.expect_err("une graine du réglage");
    assert!(message.contains("1000000000"), "{message}");
}
