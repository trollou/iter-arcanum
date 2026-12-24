//! Maquette de la spec #303 : la recherche plate contre Normal. À lancer par
//! `LIGNES=6 SIMUS=48 HORIZON=1 cargo test --release -p arcanum-players --test essai_recherche -- --ignored --nocapture`.
//! Autres variables : PARTIES, GRAINE, FILS, PLAN (coups par plan de la politique), FAISCEAU, FAISCEAU_COMBAT,
//! MARGE, FENETRE, SCENARIO (solo, blitz, coop), NORMAL=1 (que Normal), COEURS (fils par décision),
//! ARBRE=0.2 (étape B : un arbre, constante d'exploration), ELARGIR,
//! REVOIR=1 (la politique replanifie à chaque coup), PORTEFEUILLE=1 (variantes de Normal), SEGMENTS=0 (chercher à chaque coup), SUIVRE=1 (avec SEGMENTS=0, suivre la suite sans la revoir).

use std::sync::{Arc, Mutex};

use arcanum_core::{AiLevel, ScenarioId};
use arcanum_players::arena::{ArenaConfig, SeatSpec, run};
use arcanum_players::heuristic::AiParams;
use arcanum_players::search::{SearchConfig, SearchPlayer, SearchStats};

fn var<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

#[test]
#[ignore = "essai de faisabilité de la spec #303"]
fn essai() {
    let config = SearchConfig {
        lines: var("LIGNES", 6),
        rollouts: var("SIMUS", 48),
        horizon: var("HORIZON", 1),
        policy_nodes: var("PLAN", 150),
        policy_beam: var("FAISCEAU", 2),
        policy_combat_beam: var("FAISCEAU_COMBAT", 8),
        margin: var("MARGE", 0.0),
        follow: var("SUIVRE", 1) == 1,
        window: var("FENETRE", 1e9),
        threads: var("COEURS", 1),
        tree: std::env::var("ARBRE").ok().and_then(|c| c.parse().ok()),
        widen: var("ELARGIR", 1.0),
        segments: var("SEGMENTS", 1) == 1,
        portfolio: var("PORTEFEUILLE", 0) == 1,
        replan: var("REVOIR", 0) == 1,
    };
    let all: Arc<Mutex<Vec<Arc<Mutex<SearchStats>>>>> = Default::default();
    let normal = || SeatSpec::Level(AiLevel::Normal);
    let search = || {
        if var("NORMAL", 0) == 1 {
            return normal();
        }
        let (config, all) = (config.clone(), Arc::clone(&all));
        SeatSpec::Custom {
            name: "search".into(),
            make: Arc::new(move |seed| {
                let params = AiParams::embedded(AiLevel::Normal).unwrap();
                let player = SearchPlayer::new(seed, params, config.clone());
                all.lock().unwrap().push(Arc::clone(&player.stats));
                Box::new(player)
            }),
        }
    };
    let scenario = var("SCENARIO", "solo".to_string());
    let (scenario, tables) = match scenario.as_str() {
        "blitz" => (
            ScenarioId::BlitzConquest,
            vec![vec![search(), normal()], vec![normal(), search()]],
        ),
        "coop" => (ScenarioId::BlitzCooperation, vec![vec![search(), search()]]),
        _ => (ScenarioId::SoloConquest, vec![vec![search()]]),
    };
    println!("{config:?}");
    let (mut wins, mut games) = (0.0, 0.0);
    for (table, seats) in tables.into_iter().enumerate() {
        let mut arena = ArenaConfig::new(scenario, seats);
        arena.games = var("PARTIES", 20);
        arena.seed = var("GRAINE", 1000);
        arena.threads = var("FILS", 4);
        let report = run(&arena);
        for game in &report.games {
            if game.seats.is_empty() {
                println!("  graine {} : {:?}", game.seed, game.outcome);
            }
        }
        for seat in 0..arena.seats.len() {
            let me: Vec<_> = report
                .games
                .iter()
                .filter_map(|g| g.seats.get(seat))
                .collect();
            let n = me.len() as f64;
            let of = |f: &dyn Fn(&arcanum_players::arena::SeatResult) -> f64| {
                let v: Vec<f64> = me.iter().map(|s| f(s)).collect();
                let m = v.iter().sum::<f64>() / n;
                let sd = (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
                (m, sd / n.sqrt())
            };
            let (fame, fe) = of(&|s| f64::from(s.fame));
            let (score, se) = of(&|s| s.score.unwrap_or(0) as f64);
            let (cities, _) = of(&|s| f64::from(s.cities_conquered));
            let (won, _) = of(&|s| f64::from(u8::from(s.won == Some(true))));
            let (fights, _) = of(&|s| f64::from(s.fights_won));
            let (time, _) = of(&|s| s.thinking_us as f64 / 1e6);
            let (turns, _) = of(&|s| f64::from(s.turns));
            let mut each: Vec<u64> = me.iter().flat_map(|s| s.thinking_each_us.clone()).collect();
            each.sort_unstable();
            let p99 = each[each.len() * 99 / 100] as f64 / 1e6;
            println!(
                "{:<7} siège {seat} : Gloire {fame:.1} ± {fe:.1}, score {score:.1} ± {se:.1}, cités {cities:.2}, gagnées {won:.2}, combats {fights:.1}, tours {turns:.1}, {time:.0} s/partie, p99 {p99:.2} s, max {:.2} s",
                arena.seats[seat].name(),
                *each.last().unwrap() as f64 / 1e6,
            );
            println!(
                "   Gloires {:?}",
                me.iter().map(|s| s.fame).collect::<Vec<_>>()
            );
            if seat == table && scenario == ScenarioId::BlitzConquest {
                wins += won * n;
                games += n;
            }
        }
    }
    if games > 0.0 {
        println!(
            "victoires de la recherche : {:.1} % sur {games}",
            100.0 * wins / games
        );
    }
    let all = all.lock().unwrap();
    let total = all.iter().fold(SearchStats::default(), |mut sum, one| {
        let one = one.lock().unwrap();
        sum.searches += one.searches;
        sum.overruled += one.overruled;
        sum.rollouts += one.rollouts;
        sum.nanos += one.nanos;
        sum.gain += one.gain;
        sum
    });
    println!(
        "{} recherches, {} changées, gain moyen {:.2}, {} simulations à {:.1} ms",
        total.searches,
        total.overruled,
        total.gain / total.overruled.max(1) as f64,
        total.rollouts,
        total.nanos as f64 / 1e6 / total.rollouts.max(1) as f64
    );
}

/// Sur des décisions de parties de Normal en solitaire : chaque suite candidate jouée sur les mêmes
/// tirages jusqu'à la fin de partie, avec la note à la fin de chaque tour. Une ligne par simulation :
/// `D décision manche tour ligne note_du_plan tirage gloire score | note gloire score manche ; …`.
/// Variables : DECISIONS, UNE_SUR, LIGNES, TIRAGES, PLAN, FAISCEAU, FAISCEAU_COMBAT, GRAINE.
#[test]
#[ignore = "essai de faisabilité de la spec #303"]
fn decisions() {
    use arcanum_core::{GameRunner, Seat, Simulator, StepOutcome, pending_decision, view};
    use arcanum_players::arena::game_config;
    use arcanum_players::heuristic::{Ruling, plan_lines, rule, turn_end_note};
    let config = SearchConfig {
        lines: var("LIGNES", 5),
        rollouts: 0,
        horizon: usize::MAX,
        policy_nodes: var("PLAN", 400),
        policy_beam: var("FAISCEAU", 4),
        policy_combat_beam: var("FAISCEAU_COMBAT", 16),
        margin: 0.0,
        follow: true,
        window: 1e9,
        threads: 1,
        tree: None,
        widen: 1.0,
        segments: false,
        portfolio: false,
        replan: var("REVOIR", 0) == 1,
    };
    let params = AiParams::embedded(AiLevel::Normal).unwrap();
    let every = var("UNE_SUR", 23usize);
    let wanted = var("DECISIONS", 40usize);
    let draws = var("TIRAGES", 48u64);
    let base = ArenaConfig::new(
        ScenarioId::SoloConquest,
        vec![SeatSpec::Level(AiLevel::Normal)],
    );
    let (mut seen, mut taken) = (0usize, 0usize);
    'games: for game in var("GRAINE", 5000u64).. {
        let game = game_config(&base, game);
        let Seat::Ai(seat) = game.seats[0] else {
            unreachable!()
        };
        let mut runner = GameRunner::new(game, vec![arcanum_players::ai_player(&seat, 0)]);
        loop {
            let state = runner.state().clone();
            if let Some(decision) = pending_decision(&state) {
                let me = decision.player;
                let simulator = Simulator::new(&state).unwrap();
                let root = simulator.root();
                let here = view(&state, me);
                if let Ruling::Plan { forbidden } = rule(&here, &root.legal_actions(), &params) {
                    seen += 1;
                    if seen % every == 0 {
                        let (mut lines, _) = plan_lines(root, &params, &forbidden);
                        lines.truncate(config.lines);
                        if lines.len() > 1 {
                            taken += 1;
                            let jobs: Vec<(usize, u64)> = (0..draws)
                                .flat_map(|draw| (0..lines.len()).map(move |line| (line, draw)))
                                .collect();
                            let next = std::sync::atomic::AtomicUsize::new(0);
                            std::thread::scope(|scope| {
                                for _ in 0..var("FILS", 4) {
                                    scope.spawn(|| {
                                        let player =
                                            SearchPlayer::new(0, params.clone(), config.clone());
                                        loop {
                                            let job = next
                                                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                                            let Some(&(line, draw)) = jobs.get(job) else {
                                                break;
                                            };
                                            let mut marks = String::new();
                                            let mut last = (0, 0);
                                            player.rollout_with(
                                                root.determinize(draw + 1),
                                                me,
                                                &lines[line].actions,
                                                draw + 1,
                                                0,
                                                &mut |_, v| {
                                                    last = (v.fame, v.provisional_score.total());
                                                    marks += &format!(
                                                        " {:.3},{},{},{}",
                                                        turn_end_note(v, &params),
                                                        last.0,
                                                        last.1,
                                                        v.round
                                                    );
                                                },
                                            );
                                            println!(
                                                "D {taken} {} {line} {:.3} {draw} {} {} |{marks}",
                                                here.round, lines[line].value, last.0, last.1
                                            );
                                        }
                                    });
                                }
                            });
                            for line in &lines {
                                println!("S {taken} {:.2} {:?}", line.value, line.actions);
                            }
                            if taken >= wanted {
                                break 'games;
                            }
                        }
                    }
                }
            }
            if runner.step().unwrap() == StepOutcome::Finished {
                break;
            }
        }
    }
}
