//! Spec #426 : l'entraînement du juge.

use std::path::{Path, PathBuf};

use arcanum_core::{AiLevel, ScenarioId};
use arcanum_players::arena::{ArenaConfig, SeatSpec, run, series};
use arcanum_players::heuristic::AiParams;
use arcanum_players::search::{Judge, Judges, SearchParams, Target};
use arcanum_players::training::{
    PlanError, Row, Sums, TrainingError, TrainingPlan, args, seeds, train,
};
use arcanum_players::tuning::{TuningPlan, tune};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

fn scripts() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/entrainement")
}

/// Un plan de Conquête en solitaire à une génération.
fn plan_of(players: &str, games: &str, weight: &str) -> Result<TrainingPlan, PlanError> {
    let text = format!(
        "(predicts: Score, scenario: SoloConquest, generations: [(players: [{players}], games: {games}, \
         weight: {weight})])"
    );
    TrainingPlan::from_ron(&text, &scripts())
}

/// Deux générations de joueurs au hasard, vite jouées.
fn quick(predicts: &str, scenario: &str, seats: usize) -> TrainingPlan {
    let players = vec!["(level: Random)"; seats].join(", ");
    let generation =
        |games, weight| format!("(players: [{players}], games: {games}, weight: {weight})");
    let text = format!(
        "(predicts: {predicts}, scenario: {scenario}, generations: [{}, {}])",
        generation(8, "1.0"),
        generation(4, "10.0")
    );
    TrainingPlan::from_ron(&text, &scripts()).expect("plan valide")
}

// --- Plan ---

// C9 — Un plan sans partie, d'un poids nul ou négatif, ou dont un fichier manque : refusé avec le champ en cause.
#[test]
fn invalid_training_plans_are_refused() {
    let normal = "(level: Normal)";
    let field = |plan: Result<TrainingPlan, PlanError>| match plan {
        Ok(_) => String::new(),
        Err(PlanError::Field { field, .. }) => field,
        Err(other) => panic!("{other}"),
    };
    assert_eq!(field(plan_of(normal, "3", "1.0")), "");
    assert_eq!(field(plan_of(normal, "0", "1.0")), "generations[0].games");
    for weight in ["0.0", "-1.0", "NaN", "inf"] {
        assert_eq!(field(plan_of(normal, "3", weight)), "generations[0].weight");
    }
    let empty = "(predicts: Score, scenario: SoloConquest, generations: [])";
    assert_eq!(
        field(TrainingPlan::from_ron(empty, &scripts())),
        "generations"
    );
    for (players, expected) in [
        ("", "players"),
        ("(level: Normal), (level: Normal)", "players"),
        (
            "(level: Normal, params: Some(\"absent.ron\"))",
            "players[0].params",
        ),
        (
            "(level: Hard, params: Some(\"absent.ron\"))",
            "players[0].params",
        ),
        // Les paramètres d'un autre genre de niveau.
        (
            "(level: Hard, params: Some(\"normal-reduit.ron\"))",
            "players[0].params",
        ),
        (
            "(level: Random, params: Some(\"normal-reduit.ron\"))",
            "players[0].params",
        ),
        (
            "(level: Hard, judge: Some(\"absent.ron\"))",
            "players[0].judge",
        ),
        (
            "(level: Normal, judge: Some(\"solitaire-1.ron\"))",
            "players[0].judge",
        ),
    ] {
        let expected = format!("generations[0].{expected}");
        assert_eq!(field(plan_of(players, "3", "1.0")), expected, "{players}");
    }
    assert!(matches!(
        TrainingPlan::from_ron("(games: 3)", &scripts()),
        Err(PlanError::Ron(_))
    ));
    assert!(matches!(
        TrainingPlan::load(&scripts().join("absent.ron")),
        Err(PlanError::Read(_))
    ));
}

// C9 — Les plans du dépôt sont valides. Leurs joueurs sont ceux des niveaux, au calcul réduit : un poids changé dans
// un niveau se reporte dans le fichier de l'entraînement.
#[test]
fn repository_training_plans_are_valid() {
    for (file, predicts, scenario, players) in [
        ("solitaire.ron", Target::Score, ScenarioId::SoloConquest, 1),
        ("duel.ron", Target::Margin, ScenarioId::BlitzConquest, 2),
    ] {
        let plan = TrainingPlan::load(&scripts().join(file)).expect(file);
        assert_eq!((plan.predicts, plan.scenario), (predicts, scenario));
        assert_eq!(plan.generations.len(), 2);
        assert!(
            plan.generations
                .iter()
                .all(|one| one.players.len() == players)
        );
    }
    for (file, predicts) in [
        ("solitaire-1.ron", Target::Score),
        ("duel-1.ron", Target::Margin),
    ] {
        let judge = Judge::load(&scripts().join(file)).expect(file);
        assert_eq!(judge.predicts(), predicts);
    }
    let normal = AiParams::embedded(AiLevel::Normal).expect("Normal");
    let reduced = AiParams::load(&scripts().join("normal-reduit.ron")).expect("valide");
    assert!(reduced.planner.max_nodes < normal.planner.max_nodes);
    let planner = normal.planner.clone();
    assert_eq!(AiParams { planner, ..reduced }, normal);
    let hard = SearchParams::embedded(AiLevel::Hard).expect("Difficile");
    let light = SearchParams::load(&scripts().join("difficile-allege.ron")).expect("valide");
    assert!(light.rollouts < hard.rollouts);
    assert_eq!(light.judges, Judges::default());
    let light = SearchParams {
        rollouts: hard.rollouts,
        rollouts_per_turn: hard.rollouts_per_turn,
        horizon: hard.horizon,
        judges: hard.judges,
        ..light
    };
    assert_eq!(light, hard);
}

// --- Parties ---

// C10 — Le nombre de fils de calcul ne change pas les sommes. Chaque tour donne une position.
#[test]
fn training_does_not_depend_on_threads() {
    let plan = quick("Score", "SoloConquest", 1);
    let one = train(&plan, 1, 1, |_| {});
    assert_eq!(one, train(&plan, 1, 4, |_| {}));
    assert_ne!(one, train(&plan, 2, 1, |_| {}));
    assert_eq!(one.games, 12);
    assert!(one.anomalies.is_empty(), "{:?}", one.anomalies);
    // Une position par tour, une autre au choix de la tactique de chacune des six manches (MKUE p. 19), et une à
    // chaque annonce de la fin d'une manche, qui n'est pas un tour joué.
    let mut turns = 0;
    for seed in seeds(&plan, 1).concat() {
        let random = SeatSpec::Level(AiLevel::Random);
        let config = ArenaConfig {
            seed,
            ..ArenaConfig::new(ScenarioId::SoloConquest, vec![random])
        };
        turns += u64::from(run(&config).games[0].seats[0].turns);
    }
    let extra = one.turns - turns;
    assert!((12 * 6..12 * 7).contains(&extra), "{extra}");
}

// C12 — Le poids d'une génération compte dans les sommes, pas dans le nombre de parties ou de tours.
#[test]
fn generation_weight_reaches_the_sums() {
    let plan = quick("Score", "SoloConquest", 1);
    let mut even = plan.clone();
    even.generations[1].weight = 1.0;
    let (one, other) = (train(&plan, 1, 2, |_| {}), train(&even, 1, 2, |_| {}));
    assert_eq!((one.games, one.turns), (other.games, other.turns));
    assert_ne!(one, other);
}

// L5 — Les sommes sont données à chaque dixième des parties, les dernières étant le résultat.
#[test]
fn sums_are_saved_along_the_way() {
    let plan = quick("Score", "SoloConquest", 1);
    let mut saved: Vec<Sums> = Vec::new();
    let result = train(&plan, 1, 2, |sums| saved.push(sums.clone()));
    let games: Vec<u64> = saved.iter().map(|sums| sums.games).collect();
    assert_eq!(games, [2, 4, 6, 8, 10, 12]);
    assert_eq!(saved.last(), Some(&result));
}

// C15 — Une partie finie par une anomalie n'entre pas dans les sommes ; elle est comptée, avec sa graine.
#[test]
fn anomalous_games_are_not_learned() {
    struct Panics;
    impl arcanum_core::Player for Panics {
        fn request(&mut self, _: &arcanum_core::PlayerView, _: &[arcanum_core::Action]) {
            panic!("un défaut");
        }
        fn poll(&mut self) -> Option<usize> {
            None
        }
    }
    let mut plan = quick("Score", "SoloConquest", 1);
    let healthy = train(&plan, 1, 1, |_| {});
    let broken = seeds(&plan, 1)[1][2];
    let make = plan.generations[1].players[0].clone();
    // La graine d'un siège : celle de la partie, puis sa place.
    plan.generations[1].players[0] = std::sync::Arc::new(move |seed| {
        if seed == arcanum_players::ai_seed(broken, 0) {
            Box::new(Panics)
        } else {
            make(seed)
        }
    });
    let sums = train(&plan, 1, 1, |_| {});
    assert_eq!((healthy.games, sums.games), (12, 11));
    assert!(sums.turns < healthy.turns);
    assert_eq!(sums.anomalies.len(), 1);
    assert_eq!(sums.anomalies[0].0, broken);
    assert!(sums.anomalies[0].1.contains("un défaut"));
}

// C16 — Les graines d'entraînement ne servent ni au réglage, ni à deux machines, ni à deux générations.
#[test]
fn training_seeds_are_reserved() {
    let plan = TrainingPlan::load(&scripts().join("solitaire.ron")).expect("plan du dépôt");
    let mut all: Vec<u64> = (1..=8).flat_map(|run| seeds(&plan, run).concat()).collect();
    let count = all.len() as u64;
    let games: u64 = plan.generations.iter().map(|one| one.games).sum();
    assert_eq!(count, 8 * games);
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len() as u64, count);
    let file = scripts().join("../reglage/duel.ron");
    let tuning = TuningPlan::load(&file).expect("plan de réglage");
    let mut last = 0;
    let judge = |trials: &[arcanum_players::tuning::Trial]| {
        last = trials.iter().map(|trial| trial.seed).fold(last, u64::max);
        vec![Ok(0.0); trials.len()]
    };
    tune(&tuning, 3_750, 1_000, judge, |_| {});
    assert!(last > series::TUNING_SEEDS && last < all[0]);
    let line = format!("a solo-conquest normal {0}..{0}", all[0]);
    assert!(series::parse(&line).is_err());
}

// C12 — Le plan de duel apprend l'écart avec le meilleur adversaire, celui de solitaire le score : le juge appris
// d'une position dont seul le résultat change le prédit.
#[test]
fn duel_plan_learns_the_margin() {
    let duel = train(&quick("Margin", "BlitzConquest", 2), 1, 2, |_| {});
    assert_eq!(duel.predicts, Target::Margin);
    assert_eq!(duel.features, Target::Margin.names());
    // Les deux joueurs d'une partie apprennent des écarts opposés.
    let constant = |predicts: Target| {
        let mut sums = Sums::new(predicts, ScenarioId::BlitzConquest);
        let row = Row {
            round: 1,
            features: vec![0.0; predicts.names().len()],
        };
        for seed in 0..10 {
            let seats = [vec![row.clone()], Vec::new()];
            sums.add_game(seed, 1.0, &seats, &[70.0, 45.0]);
        }
        sums.train().expect("assez de parties").judge.to_ron()
    };
    assert!(constant(Target::Margin).contains("constant: 25.0"));
    assert!(constant(Target::Score).contains("constant: 70.0"));
}

// --- Régression ---

/// Des parties dont le résultat suit une formule : constante 5, chaque unité 2 + 1,5 × temps restant, chaque sort
/// 4, chaque Blessure -3 × temps restant, et un bruit.
fn formula_games(games: std::ops::Range<u64>, sums: &mut Sums) {
    let names = sums.predicts.names();
    let place = |name: &str| {
        names
            .iter()
            .position(|known| *known == name)
            .expect("connue")
    };
    for game in games {
        let mut rng = ChaCha8Rng::seed_from_u64(game);
        // Une position par partie : le résultat est celui de la partie.
        let mut features = vec![0.0; names.len()];
        let left = rng.random_range(0.0..6.0);
        let mut draw = |name: &str, most: u32| {
            let value = f64::from(rng.random_range(0..=most));
            features[place(name)] = value;
            value
        };
        let score = draw("score", 60);
        let (units, spells, wounds) = (draw("units", 5), draw("spells", 4), draw("wounds", 6));
        draw("crystals", 9);
        let noise: f64 = rng.random_range(-1.0..1.0);
        features[place("time_left")] = left;
        // Une grandeur qui ne varie jamais (C13).
        features[place("armor")] = 3.0;
        let outcome =
            score + 5.0 + units * (2.0 + 1.5 * left) + 4.0 * spells - 3.0 * left * wounds + noise;
        let row = Row {
            round: 6 - left as u32,
            features,
        };
        sums.add_game(game, 1.0, &[vec![row]], &[outcome]);
    }
}

fn formula(games: std::ops::Range<u64>) -> Sums {
    let mut sums = Sums::new(Target::Score, ScenarioId::SoloConquest);
    formula_games(games, &mut sums);
    sums
}

/// Les deux coefficients d'une grandeur, lus dans le fichier du juge.
fn weights(judge: &Judge, name: &str) -> (f64, f64) {
    let text = judge.to_ron();
    let start = format!("(\"{name}\", ");
    let line = text
        .lines()
        .find_map(|line| line.trim().strip_prefix(&start));
    let line = line.expect("grandeur écrite").trim_end_matches("),");
    let (a, b) = line.split_once(", ").expect("deux coefficients");
    (a.parse().expect("nombre"), b.parse().expect("nombre"))
}

// C12 — L'entraînement retrouve les coefficients d'une formule connue, et dit ce qu'il explique.
#[test]
fn training_recovers_a_known_formula() {
    let trained = formula(0..3_000).train().expect("assez de parties");
    let close = |name: &str, a: f64, b: f64| {
        let found = weights(&trained.judge, name);
        let near = |x: f64, y: f64| (x - y).abs() < 0.1;
        assert!(near(found.0, a) && near(found.1, b), "{name} : {found:?}");
    };
    close("units", 2.0, 1.5);
    close("spells", 4.0, 0.0);
    close("wounds", 0.0, -3.0);
    close("crystals", 0.0, 0.0);
    close("score", 0.0, 0.0);
    let rounds: Vec<u32> = trained.explained.iter().map(|(round, _)| *round).collect();
    assert_eq!(rounds, [1, 2, 3, 4, 5, 6]);
    assert!(
        trained
            .explained
            .iter()
            .all(|(_, share)| *share > 0.99 && *share <= 1.0)
    );
    // Un petit bruit : la régularisation la plus faible.
    assert_eq!(trained.ridge, 0.001);
}

// C14 — La part expliquée se mesure manche par manche, sur des parties que le juge n'a pas vues : du bruit pur n'est
// pas expliqué, même avec beaucoup de grandeurs.
#[test]
fn explained_share_is_measured_on_unseen_games() {
    let names = Target::Score.names();
    let place = |name: &str| {
        names
            .iter()
            .position(|known| *known == name)
            .expect("connue")
    };
    let mut sums = Sums::new(Target::Score, ScenarioId::SoloConquest);
    for game in 0..400 {
        let mut rng = ChaCha8Rng::seed_from_u64(game);
        let mut features: Vec<f64> = names.iter().map(|_| rng.random_range(-1.0..1.0)).collect();
        (features[place("score")], features[place("units")]) = (0.0, 0.0);
        let noise = rng.random_range(-10.0..10.0);
        let row = |round, features| vec![vec![Row { round, features }]];
        sums.add_game(game, 1.0, &row(1, features.clone()), &[noise]);
        features = vec![0.0; names.len()];
        features[place("units")] = rng.random_range(-100.0..100.0);
        let outcome = 5.0 * features[place("units")] + noise;
        sums.add_game(game, 1.0, &row(2, features), &[outcome]);
    }
    let explained = sums.train().expect("assez de parties").explained;
    let shares: Vec<f64> = explained.iter().map(|(_, share)| *share).collect();
    assert!((-1.0..0.1).contains(&shares[0]), "{shares:?}");
    assert!(shares[1] > 0.98, "{shares:?}");
}

// Modèle, « L'entraînement » — Une partie de poids 10 compte autant que dix pareilles.
#[test]
fn heavier_games_count_more() {
    let constant = |weights: [f64; 2]| {
        let mut sums = Sums::new(Target::Score, ScenarioId::SoloConquest);
        let row = Row {
            round: 1,
            features: vec![0.0; Target::Score.names().len()],
        };
        for seed in 0..10 {
            for (weight, outcome) in weights.into_iter().zip([10.0, 32.0]) {
                sums.add_game(seed, weight, &[vec![row.clone()]], &[outcome]);
            }
        }
        sums.train().expect("assez de parties").judge.to_ron()
    };
    assert!(constant([1.0, 1.0]).contains("constant: 21.0"));
    assert!(constant([1.0, 10.0]).contains("constant: 30.0"));
}

// C13 — Une grandeur qui ne varie jamais reçoit des coefficients nuls, même par son produit avec le temps restant.
#[test]
fn constant_features_get_no_weight() {
    let judge = formula(0..200).train().expect("assez de parties").judge;
    assert_eq!(weights(&judge, "armor"), (0.0, 0.0));
    assert_eq!(weights(&judge, "level"), (0.0, 0.0));
    assert_ne!(weights(&judge, "units"), (0.0, 0.0));
}

// C13 — De même un produit qui ne varie pas : ici la partie est toujours finie, le temps restant toujours nul.
#[test]
fn constant_products_get_no_weight() {
    let mut sums = Sums::new(Target::Score, ScenarioId::SoloConquest);
    let names = Target::Score.names();
    let units = names
        .iter()
        .position(|name| *name == "units")
        .expect("connue");
    for game in 0..50_u32 {
        let mut features = vec![0.0; names.len()];
        features[units] = f64::from(game % 4);
        let outcome = 10.0 + 2.0 * features[units];
        let row = Row { round: 6, features };
        sums.add_game(u64::from(game), 1.0, &[vec![row]], &[outcome]);
    }
    let found = weights(&sums.train().expect("juge").judge, "units");
    assert!((found.0 - 2.0).abs() < 0.01 && found.1 == 0.0, "{found:?}");
}

// C11 — Deux lots réunis donnent le même juge que les mêmes parties en un seul, aux arrondis près.
#[test]
fn merged_batches_match_one_run() {
    let whole = formula(0..300);
    let mut merged = formula(0..120);
    merged.merge(&formula(120..300)).expect("même plan");
    assert_eq!((merged.games, merged.turns), (300, 300));
    let (one, two) = (whole.train().expect("juge"), merged.train().expect("juge"));
    assert_eq!(one.ridge, two.ridge);
    for name in Target::Score.names() {
        let (a, b) = (weights(&one.judge, name), weights(&two.judge, name));
        assert!(
            (a.0 - b.0).abs() < 1e-4 && (a.1 - b.1).abs() < 1e-4,
            "{name}"
        );
    }
    // Les lots d'une autre version, ou d'un autre plan.
    let mut older = formula(0..10);
    older.features[3] = "renamed".to_string();
    assert_eq!(merged.merge(&older), Err(TrainingError::Different));
    assert_eq!(older.train().map(|_| ()), Err(TrainingError::Different));
    let duel = Sums::new(Target::Margin, ScenarioId::BlitzConquest);
    assert_eq!(merged.merge(&duel), Err(TrainingError::Different));
    let elsewhere = Sums::new(Target::Score, ScenarioId::BlitzCooperation);
    assert_eq!(merged.merge(&elsewhere), Err(TrainingError::Different));
    // Une seule partie ne se vérifie sur aucune autre.
    let few = formula(0..1).train().map(|_| ());
    assert_eq!(few, Err(TrainingError::TooFew));
}

// --- Exécutable ---

// C11 — `train` écrit des sommes, `--merge` en tire un juge que le jeu sait lire.
#[test]
fn train_writes_sums_that_merge_reads() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("entrainement-426");
    std::fs::create_dir_all(&dir).expect("dossier");
    let plan = dir.join("plan.ron");
    let text = "(predicts: Score, scenario: SoloConquest, generations: [(players: [(level: Random)], \
                games: 6, weight: 1.0)])";
    std::fs::write(&plan, text).expect("plan");
    let run = |args: &[&str]| {
        let run = std::process::Command::new(env!("CARGO_BIN_EXE_train"))
            .args(args)
            .current_dir(&dir)
            .output();
        let run = run.expect("train");
        (
            run.status.code(),
            String::from_utf8_lossy(&run.stdout).into_owned(),
            String::from_utf8_lossy(&run.stderr).into_owned(),
        )
    };
    for seed in ["1", "2"] {
        let out = format!("{seed}.ron");
        let (code, _, error) = run(&["--plan", "plan.ron", "--seed", seed, "--out", &out]);
        assert_eq!(code, Some(0), "{error}");
    }
    let (code, text, error) = run(&["--merge", "1.ron", "--merge", "2.ron"]);
    assert_eq!(code, Some(0), "{error}");
    assert!(text.contains("SoloConquest: 12 games"), "{text}");
    assert!(text.contains("round 6: "), "{text}");
    assert_eq!(
        Judge::from_ron(&text).expect("un juge").predicts(),
        Target::Score
    );
    for args in [
        ["--merge", "absent.ron", "--merge", "1.ron"],
        ["--plan", "absent.ron", "--out", "3.ron"],
    ] {
        let (code, _, error) = run(&args);
        assert_eq!(code, Some(2));
        assert!(error.contains("absent.ron"), "{error}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

// Les arguments de `train`, et les refus qui les nomment.
#[test]
fn train_arguments_are_read() {
    use args::{Command, parse};
    let read = |line: &str| {
        let args: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        parse(&args)
    };
    assert_eq!(
        read("--plan p.ron --seed 3 --threads 2 --out o.ron"),
        Ok(Command::Play {
            plan: "p.ron".into(),
            seed: 3,
            threads: 2,
            out: "o.ron".into(),
        })
    );
    assert!(matches!(
        read("--plan p --out o"),
        Ok(Command::Play { seed: 1, .. })
    ));
    assert_eq!(
        read("--merge a --merge b"),
        Ok(Command::Merge(vec!["a".into(), "b".into()]))
    );
    assert_eq!(read("--help"), Ok(Command::Help));
    for (line, expected) in [
        ("--out o", "--plan"),
        ("--plan p", "--out"),
        ("--plan p --seed 0 --out o", "--seed"),
        ("--plan p --threads x --out o", "--threads"),
        ("--plan p --out", "--out"),
        ("--merge a --seed 2", "--seed"),
        ("--colour red", "--colour"),
    ] {
        let refused = read(line).expect_err(line);
        assert!(refused.contains(expected), "{line} : {refused}");
    }
}
