// Essai jetable : A=<fichier ron | normal | easy> contre B=… en éclair, solo ou coop.
#![allow(clippy::all)]
use arcanum_core::{AiLevel, ScenarioId};
use arcanum_players::arena::{ArenaConfig, SeatSpec, run};
use arcanum_players::heuristic::AiParams;
use arcanum_players::search::{SearchParams, SearchPlayer};
use std::sync::{Arc, Mutex};
fn var<T: std::str::FromStr>(n: &str, d: T) -> T {
    std::env::var(n)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(d)
}
fn seat(name: &str) -> SeatSpec {
    match name {
        "normal" => SeatSpec::Level(AiLevel::Normal),
        "easy" => SeatSpec::Level(AiLevel::Easy),
        file => {
            let text = std::fs::read_to_string(file).unwrap();
            let params = SearchParams::from_ron(&text).unwrap();
            let cores = var("COEURS", 1usize);
            SeatSpec::Custom {
                name: file.rsplit('/').next().unwrap().into(),
                make: Arc::new(move |seed| {
                    let mut normal = AiParams::embedded(AiLevel::Normal).unwrap();
                    normal.note.opponents = var("OPP", normal.note.opponents);
                    normal.planner.max_nodes = var("NOEUDS", normal.planner.max_nodes);
                    Box::new(SearchPlayer::new(seed, normal, params.clone(), cores))
                }),
            }
        }
    }
}
#[test]
#[ignore = "essai de la spec #303"]
fn essai() {
    let a = var("A", "normal".to_string());
    let b = var("B", "normal".to_string());
    let (scenario, tables) = match var("SCENARIO", "solo".to_string()).as_str() {
        "blitz" => (
            ScenarioId::BlitzConquest,
            vec![vec![seat(&a), seat(&b)], vec![seat(&b), seat(&a)]],
        ),
        "coop" => (ScenarioId::BlitzCooperation, vec![vec![seat(&a), seat(&a)]]),
        _ => (ScenarioId::SoloConquest, vec![vec![seat(&a)]]),
    };
    let duel = tables.len() == 2;
    let (mut wins, mut n) = (0.0, 0.0);
    let mut fames: [Vec<f64>; 2] = Default::default();
    let mut decisions: Vec<u64> = vec![];
    let (mut time, mut turns, mut cities, mut won) = ([0.0; 2], 0.0, 0.0, 0.0);
    for (place, seats) in tables.into_iter().enumerate() {
        let mut arena = ArenaConfig::new(scenario, seats);
        arena.games = var("PARTIES", 20);
        arena.seed = var("GRAINE", 1000);
        arena.threads = var("FILS", 3);
        let report = run(&arena);
        for g in &report.games {
            if g.seats.is_empty() {
                println!("ANOMALIE {} {:?}", g.seed, g.outcome);
                continue;
            }
            let me = &g.seats[place];
            n += 1.0;
            won += f64::from(u8::from(me.won == Some(true)));
            if duel {
                wins += f64::from(u8::from(me.won == Some(true)));
                fames[1].push(f64::from(g.seats[1 - place].fame));
                time[1] += g.seats[1 - place].thinking_us as f64 / 1e6;
            }
            fames[0].push(f64::from(me.fame));
            time[0] += me.thinking_us as f64 / 1e6;
            turns += f64::from(me.turns);
            cities += f64::from(u8::from(me.cities_conquered > 0));
            decisions.extend(&me.thinking_each_us);
            if let Ok(file) = std::env::var("BRUT") {
                use std::io::Write;
                let rival = if duel { g.seats[1 - place].fame } else { 0 };
                let rs = if duel {
                    g.seats[1 - place].score.unwrap_or(0)
                } else {
                    0
                };
                let line = format!(
                    "{} {} {place} {} {rival} {} {rs} {} {} {:.1} {}\n",
                    var("NOM", "?".to_string()),
                    g.seed,
                    me.fame,
                    me.score.unwrap_or(0),
                    u8::from(me.won == Some(true)),
                    me.cities_conquered,
                    me.thinking_us as f64 / 1e6,
                    me.turns
                );
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(file)
                    .unwrap()
                    .write_all(line.as_bytes())
                    .unwrap();
            }
        }
    }
    let stat = |v: &[f64]| {
        let m = v.iter().sum::<f64>() / v.len() as f64;
        let s = (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() as f64 - 1.0)).sqrt();
        format!("{m:.1} ± {:.1}", s / (v.len() as f64).sqrt())
    };
    decisions.sort_unstable();
    println!(
        "{a} : Gloire {}, cité prise {:.0} %, gagnées {:.0} %, {:.0} s/partie, {:.2} s/tour, p99 coup {:.2}, max {:.2}",
        stat(&fames[0]),
        100.0 * cities / n,
        100.0 * won / n,
        time[0] / n,
        time[0] / turns,
        decisions[decisions.len() * 99 / 100] as f64 / 1e6,
        *decisions.last().unwrap() as f64 / 1e6
    );
    if duel {
        println!(
            "{b} : Gloire {}, {:.0} s/partie ; victoires de {a} : {:.1} % ± {:.1} sur {n}",
            stat(&fames[1]),
            time[1] / n,
            100.0 * wins / n,
            100.0 * (wins / n * (1.0 - wins / n) / n).sqrt()
        );
    }
    let _ = Mutex::new(());
}
