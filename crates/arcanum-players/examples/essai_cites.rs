//! Essai de faisabilité de la spec #358 (jamais fusionné) : où en est un ordinateur à la fin de chaque manche ?
//! cargo run --release -p arcanum-players --example essai_cites -- solo|coop <joueur> <graine> <parties> [-v]
//! <joueur> : normal, hard, expert, fichier.ron (poids de Normal), hard+fichier.ron (poids sous la recherche).
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use arcanum_core::*;
use arcanum_players::ai_seed;
use arcanum_players::heuristic::{AiParams, HeuristicPlayer};
use arcanum_players::search::{SearchParams, SearchPlayer};

/// Des poids différents selon la manche : `a.ron@1,b.ron@3`.
struct Phased(Vec<(u32, Box<dyn Player>)>, usize);
impl Player for Phased {
    fn request(&mut self, v: &PlayerView, l: &[Action]) {
        self.0[0].1.request(v, l)
    }
    fn poll(&mut self) -> Option<usize> {
        self.0[self.1].1.poll()
    }
    fn simulates(&self) -> bool {
        true
    }
    fn request_with_simulator(&mut self, v: &PlayerView, l: &[Action], s: Simulator) {
        self.1 = self
            .0
            .iter()
            .rposition(|(r, _)| *r <= v.round.max(1))
            .unwrap_or(0);
        self.0[self.1].1.request_with_simulator(v, l, s)
    }
}

pub fn player(spec: &str, seed: u64) -> Box<dyn Player> {
    if spec.contains('@') {
        let (level, phases) = spec.split_once('+').map_or(("", spec), |(a, b)| (a, b));
        return Box::new(Phased(
            phases
                .split(',')
                .map(|one| {
                    let (file, round) = one.split_once('@').unwrap();
                    let spec = if level.is_empty() {
                        file.to_string()
                    } else {
                        format!("{level}+{file}")
                    };
                    (round.parse().unwrap(), player(&spec, seed))
                })
                .collect(),
            0,
        ));
    }
    let (search, weights) = match spec.split_once('+') {
        Some((level, file)) => (Some(level), file),
        None if spec == "hard" || spec == "expert" || spec.ends_with(".search.ron") => {
            (Some(spec), "normal")
        }
        None => (None, spec),
    };
    let weights = if weights == "normal" {
        AiParams::embedded(AiLevel::Normal).unwrap()
    } else {
        AiParams::from_ron(&std::fs::read_to_string(weights).unwrap()).unwrap()
    };
    match search {
        None => Box::new(HeuristicPlayer::new(seed, weights)),
        Some("hard") => Box::new(SearchPlayer::new(
            seed,
            weights,
            SearchParams::embedded(AiLevel::Hard).unwrap(),
            1,
        )),
        Some("expert") => Box::new(SearchPlayer::new(
            seed,
            weights,
            SearchParams::embedded(AiLevel::Expert).unwrap(),
            1,
        )),
        Some(file) => Box::new(SearchPlayer::new(
            seed,
            weights,
            SearchParams::load(file.as_ref()).unwrap(),
            1,
        )),
    }
}

#[derive(Default, Clone, Debug)]
struct Game {
    seed: u64,
    /// Par manche : mesures nommées.
    rounds: Vec<Vec<f64>>,
    revealed: usize,
    conquered: usize,
    defeated: usize,
    assaults: usize,
    won: bool,
    fame: f64,
    log: String,
    secs: f64,
    turns: Vec<(u32, usize, usize)>,
}

const NAMES: [&str; 13] = [
    "Gloire",
    "niveau",
    "unités",
    "niv.unités",
    "cartes+",
    "Bless.",
    "main",
    "tours",
    "tuiles",
    "cités",
    "déf.reste",
    "distance",
    "réput.",
];

fn play(coop: bool, spec: &str, seed: u64) -> Game {
    let start = std::time::Instant::now();
    let scenario = Scenario::of(if coop {
        ScenarioId::BlitzCooperation
    } else {
        ScenarioId::SoloConquest
    });
    let n = if coop { 2 } else { 1 };
    let mut heroes = Hero::ALL.to_vec();
    let shift = seed as usize % 4;
    heroes.rotate_left(shift);
    heroes.truncate(n);
    let players: Vec<Box<dyn Player>> = (0..n).map(|i| player(spec, ai_seed(seed, i))).collect();
    let config = GameConfig {
        heroes,
        seats: (0..n)
            .map(|i| {
                Seat::Ai(AiSeat {
                    level: AiLevel::Normal,
                    seed: ai_seed(seed, i),
                })
            })
            .collect(),
        ..GameConfig::solo(seed, scenario, Hero::Arythea)
    };
    let mut runner = GameRunner::new(config, players);
    let stop: u32 = std::env::var("STOP")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(99);
    while runner.state().round() < stop {
        match runner.step() {
            Ok(StepOutcome::Finished) => break,
            Ok(_) => {}
            Err(error) => {
                eprintln!("graine {seed}: {error}");
                break;
            }
        }
    }
    let mut game = Game {
        seed,
        secs: start.elapsed().as_secs_f64(),
        ..Game::default()
    };
    let records = runner.decision_log().entries();
    let mine: Vec<_> = records.iter().filter(|r| r.player == PlayerId(0)).collect();
    let last = mine.last().map_or(0, |r| r.view.round);
    for round in 1..=last {
        let here: Vec<_> = mine.iter().filter(|r| r.view.round == round).collect();
        let Some(v) = here.last().map(|r| &r.view) else {
            continue;
        };
        let mut turns: Vec<u32> = here.iter().map(|r| r.view.turn).collect();
        turns.dedup();
        let cards = || {
            v.hand
                .iter()
                .chain(&v.deck_cards)
                .chain(&v.discard)
                .chain(v.play_area.iter().map(|p| &p.card))
        };
        let left = |hex: &Hex| {
            v.enemy_tokens.get(hex).map_or(0, Vec::len)
                + v.face_down_defenders.get(hex).map_or(0, Vec::len)
        };
        let standing: Vec<Hex> = v
            .cities
            .iter()
            .filter(|(_, c)| c.leader.is_none())
            .map(|(h, _)| *h)
            .collect();
        let dist = v.figure.and_then(|f| {
            standing
                .iter()
                .map(|&c| arcanum_players::heuristic::distance(f, c))
                .min()
        });
        game.rounds.push(vec![
            v.fame as f64,
            v.level as f64,
            v.units.len() as f64,
            v.units
                .iter()
                .map(|u| f64::from(u.card.unit.definition().level))
                .sum(),
            cards()
                .filter(|c| !c.card().is_wound() && !matches!(c.card(), DeedCard::Basic(_)))
                .count() as f64,
            cards().filter(|c| c.card().is_wound()).count() as f64,
            v.hand_limit as f64,
            turns.len() as f64,
            (v.tile_deck.countryside + v.tile_deck.core) as f64,
            v.cities.len() as f64,
            standing.iter().map(left).sum::<usize>() as f64,
            dist.map_or(f64::NAN, f64::from),
            v.reputation.value() as f64,
        ]);
    }
    // Ce que rapporte chaque tour : du premier état d'un tour au premier du suivant.
    let mut starts: Vec<&PlayerView> = Vec::new();
    for r in &mine {
        if starts
            .last()
            .is_none_or(|v| (v.round, v.turn) != (r.view.round, r.view.turn))
            && r.view.tactic.is_some()
        {
            starts.push(&r.view);
        }
    }
    for w in starts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let cards = |v: &PlayerView| {
            v.hand
                .iter()
                .chain(&v.deck_cards)
                .chain(&v.discard)
                .chain(v.play_area.iter().map(|p| &p.card))
                .filter(|c| !c.card().is_wound())
                .count()
        };
        let tiles = |v: &PlayerView| v.tile_deck.countryside + v.tile_deck.core;
        let units = |v: &PlayerView| {
            v.units
                .iter()
                .map(|u| u32::from(u.card.unit.definition().level))
                .sum::<u32>()
        };
        let kind = if b.fame > a.fame {
            0
        } else if units(b) > units(a) {
            1
        } else if cards(b) > cards(a) {
            2
        } else if tiles(b) < tiles(a) {
            3
        } else if b.figure != a.figure {
            4
        } else {
            5
        };
        game.turns.push((a.round, kind, a.hand.len()));
    }
    let (mut round, mut turn) = (0, 0);
    for r in records {
        let v = &r.view;
        if (v.round, v.turn) != (round, turn) {
            (round, turn) = (v.round, v.turn);
            game.log += &format!(
                "\n M{round} T{turn} j{} G{} n{} u{} main{:?} case{:?}\n   ",
                r.player.0,
                v.fame,
                v.level,
                v.units.len(),
                v.hand
                    .iter()
                    .map(|c| format!("{:?}", c.card()))
                    .collect::<Vec<_>>(),
                v.figure.map(|h| (h.q, h.r))
            );
        }
        game.log += &format!("{:?}; ", r.legal_actions[r.chosen]);
    }
    for e in runner.log().entries() {
        match &e.event {
            Event::CityPlaced { .. } => game.revealed += 1,
            Event::CityConquered { .. } => game.conquered += 1,
            Event::CityShieldPlaced { .. } => game.defeated += 1,
            Event::CombatStarted { enemies, .. }
                if enemies
                    .iter()
                    .any(|(h, _)| runner.state().cities().contains_key(h)) =>
            {
                game.assaults += 1
            }
            _ => {}
        }
    }
    let total = if coop { 2 } else { 2 };
    game.won = game.conquered == total;
    game.fame = runner.state().fame(PlayerId(0)) as f64;
    game
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    arcanum_players::heuristic::KEEP.store(std::env::var("KEEP").is_ok(), Ordering::Relaxed);
    let coop = args[0] == "coop";
    let (first, count): (u64, usize) = (args[2].parse().unwrap(), args[3].parse().unwrap());
    let verbose = args.iter().any(|a| a == "-v");
    let next = AtomicUsize::new(0);
    let games = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    if k >= count {
                        break;
                    }
                    let game = play(coop, &args[1], first + k as u64);
                    games.lock().unwrap().push(game);
                }
            });
        }
    });
    let mut games = games.into_inner().unwrap();
    games.sort_by_key(|g| g.seed);
    if verbose {
        for g in &games {
            println!("=== {}{}", g.seed, g.log);
        }
    }
    println!("manche {}", NAMES.join(" | "));
    for r in 0..6 {
        let rows: Vec<&Vec<f64>> = games.iter().filter_map(|g| g.rounds.get(r)).collect();
        if rows.is_empty() {
            break;
        }
        let cells: Vec<String> = (0..NAMES.len())
            .map(|i| {
                let v: Vec<f64> = rows.iter().map(|x| x[i]).filter(|x| !x.is_nan()).collect();
                format!("{:.1}", v.iter().sum::<f64>() / v.len().max(1) as f64)
            })
            .collect();
        println!("{} ({}) {}", r + 1, rows.len(), cells.join(" | "));
    }
    println!("tours : Gloire | unité | carte | tuile | déplacement seul | rien");
    for r in 1..=6 {
        let here: Vec<_> = games
            .iter()
            .flat_map(|g| &g.turns)
            .filter(|t| t.0 == r)
            .collect();
        let part = |k| 100 * here.iter().filter(|t| t.1 == k).count() / here.len().max(1);
        println!(
            "t{r} ({}) {:?}",
            here.len(),
            (0..6).map(part).collect::<Vec<_>>()
        );
    }
    let n = games.len() as f64;
    let mean = |f: &dyn Fn(&Game) -> f64| games.iter().map(f).sum::<f64>() / n;
    println!(
        "{} : Gloire {:.1} ; cités révélées {:.2} ; assauts {:.2} ; défenseurs vaincus {:.2} ; une cité {:.0} % ; toutes {:.0} % ; {:.0} s/partie",
        args[1],
        mean(&|g| g.fame),
        mean(&|g| g.revealed as f64),
        mean(&|g| g.assaults as f64),
        mean(&|g| g.defeated as f64),
        100.0 * mean(&|g| f64::from(u8::from(g.conquered > 0))),
        100.0 * mean(&|g| f64::from(u8::from(g.won))),
        mean(&|g| g.secs)
    );
}
