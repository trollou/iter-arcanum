//! Essai de faisabilité de la spec #201 (maquette, jamais fusionnée) : coût du clone, d'une recherche
//! en faisceau, et frontières par action. Lancer en release : `cargo test --release -p arcanum-players --test essai_201 -- --ignored --nocapture`.

use std::time::Instant;

use arcanum_core::{
    Action, Event, GameRngs, GameState, PlayerId, PlayerView, ScenarioId, apply, decide,
    legal_actions, new_game, pending_decision, view,
};
use arcanum_players::arena::{ArenaConfig, SeatSpec, game_config};
use arcanum_players::grouping::group_actions;

fn eval(v: &PlayerView) -> f64 {
    let wounds = v.hand.iter().filter(|c| c.card().is_wound()).count() as f64;
    f64::from(v.fame) * 1.0
        + f64::from(v.level) * 5.0
        + v.units.len() as f64 * 8.0
        + f64::from(v.inventory.total()) * 2.0
        + v.mana_tokens.len() as f64 * 0.5
        + f64::from(v.move_points) * 0.3
        + f64::from(v.influence_points.max(0)) * 0.3
        - wounds * 3.0
}

struct Stats {
    clone_ns: Vec<u128>,
    node_ns: Vec<u128>,
    beam: Vec<(usize, usize, u128, usize)>, // (largeur, noeuds, µs, profondeur)
    reps: usize,
    blocking: usize,
    rng_moved_without_block: usize,
}

/// Développe une action sur une copie : Some(état) si rien ne bloque et que le joueur décide encore.
#[allow(clippy::large_enum_variant)] // maquette : le vrai `SimStep` boxera son nœud.
enum Out {
    Next(GameState),
    Frontier,
}

fn expand(state: &GameState, me: PlayerId, action: &Action, stats: &mut Stats) -> Out {
    let t = Instant::now();
    let mut rngs = GameRngs::new(0);
    let before = rngs.positions();
    let Ok(events) = decide(state, me, action, &mut rngs) else {
        return Out::Frontier;
    };
    let blocks = events.iter().any(Event::blocks_undo);
    if !blocks && rngs.positions() != before {
        stats.rng_moved_without_block += 1;
    }
    if blocks {
        stats.blocking += 1;
        return Out::Frontier;
    }
    let next = events.iter().fold(state.clone(), apply);
    stats.node_ns.push(t.elapsed().as_nanos());
    if pending_decision(&next).map(|d| d.player) != Some(me) {
        return Out::Frontier;
    }
    Out::Next(next)
}

/// Recherche en faisceau jusqu'aux frontières ; rend l'indice légal de la première action.
fn beam(state: &GameState, me: PlayerId, width: usize, stats: &mut Stats, cap: usize) -> usize {
    let t = Instant::now();
    let root_view = view(state, me);
    let root_legal = legal_actions(state, me);
    let groups = group_actions(&root_view, &root_legal);
    let mut best = (f64::MIN, groups[0].representative);
    let mut nodes = 0usize;
    let mut depth = 0usize;
    // (état, première action, valeur)
    let mut frontier: Vec<(GameState, usize)> = Vec::new();
    let base = eval(&root_view);
    for g in &groups {
        nodes += 1;
        match expand(state, me, &root_legal[g.representative], stats) {
            Out::Next(s) => frontier.push((s, g.representative)),
            Out::Frontier => {
                if base > best.0 {
                    best = (base, g.representative);
                }
            }
        }
    }
    let score = |s: &GameState| eval(&view(s, me));
    while !frontier.is_empty() && nodes < cap {
        depth += 1;
        let mut scored: Vec<(f64, GameState, usize)> =
            frontier.drain(..).map(|(s, f)| (score(&s), s, f)).collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0));
        scored.truncate(width);
        for (value, s, first) in scored {
            if value > best.0 {
                best = (value, first);
            }
            let v = view(&s, me);
            let legal = legal_actions(&s, me);
            for g in group_actions(&v, &legal) {
                nodes += 1;
                if let Out::Next(n) = expand(&s, me, &legal[g.representative], stats) {
                    frontier.push((n, first));
                }
            }
        }
    }
    stats
        .beam
        .push((width, nodes, t.elapsed().as_micros(), depth));
    best.1
}

fn pct(v: &mut [u128], p: f64) -> u128 {
    if v.is_empty() {
        return 0;
    }
    v.sort_unstable();
    v[((v.len() - 1) as f64 * p) as usize]
}

#[test]
#[ignore]
fn essai_201() {
    for (scenario, players) in [
        (ScenarioId::SoloConquest, 1),
        (ScenarioId::BlitzConquest, 2),
        (ScenarioId::FullCooperation, 3),
    ] {
        for seed in 1..=2 {
            let mut cfg = ArenaConfig::new(
                scenario,
                vec![SeatSpec::Level(arcanum_core::AiLevel::Random); players],
            );
            cfg.seed = seed;
            let config = game_config(&cfg, 0);
            let mut rngs = config.rngs();
            let mut state = new_game(&config, &mut rngs)
                .iter()
                .fold(GameState::default(), apply);
            let mut stats = Stats {
                clone_ns: vec![],
                node_ns: vec![],
                beam: vec![],
                reps: 0,
                blocking: 0,
                rng_moved_without_block: 0,
            };
            let mut decisions = 0;
            let start = Instant::now();
            while let Some(d) = pending_decision(&state) {
                decisions += 1;
                if decisions > 4000 {
                    break;
                }
                let t = Instant::now();
                let c = state.clone();
                stats.clone_ns.push(t.elapsed().as_nanos());
                drop(c);
                let me = d.player;
                let v = view(&state, me);
                let legal = legal_actions(&state, me);
                stats.reps += group_actions(&v, &legal).len();
                let _ = beam(&state, me, 1, &mut stats, 20_000);
                let chosen = beam(&state, me, 4, &mut stats, 20_000);
                let _ = beam(&state, me, 8, &mut stats, 20_000);
                let events = decide(&state, me, &legal[chosen], &mut rngs).expect("légale");
                state = events.iter().fold(state, apply);
            }
            let total = start.elapsed();
            println!(
                "{scenario:?} {players}p graine {seed}: {decisions} décisions, fin {:?}, {:.1} s, manche {}",
                state_end(&state),
                total.as_secs_f64(),
                view(&state, PlayerId(0)).round
            );
            println!(
                "  clone p50 {} µs p99 {} µs ; noeud (decide+apply+clone) p50 {} µs p99 {} µs ; frontières {} / rng sans blocage {}",
                pct(&mut stats.clone_ns, 0.5) / 1000,
                pct(&mut stats.clone_ns, 0.99) / 1000,
                pct(&mut stats.node_ns, 0.5) / 1000,
                pct(&mut stats.node_ns, 0.99) / 1000,
                stats.blocking,
                stats.rng_moved_without_block
            );
            for w in [1, 4, 8] {
                let mut nodes: Vec<u128> = stats
                    .beam
                    .iter()
                    .filter(|b| b.0 == w)
                    .map(|b| b.1 as u128)
                    .collect();
                let mut us: Vec<u128> = stats
                    .beam
                    .iter()
                    .filter(|b| b.0 == w)
                    .map(|b| b.2)
                    .collect();
                let mut depth: Vec<u128> = stats
                    .beam
                    .iter()
                    .filter(|b| b.0 == w)
                    .map(|b| b.3 as u128)
                    .collect();
                let sum: u128 = us.iter().sum();
                println!(
                    "  faisceau {w}: noeuds p50 {} p95 {} max {} ; temps p50 {} µs p95 {} µs p99 {} µs max {} ms ; total {:.1} s ; profondeur p50 {} p95 {} max {}",
                    pct(&mut nodes, 0.5),
                    pct(&mut nodes, 0.95),
                    pct(&mut nodes, 1.0),
                    pct(&mut us, 0.5),
                    pct(&mut us, 0.95),
                    pct(&mut us, 0.99),
                    pct(&mut us, 1.0) / 1000,
                    sum as f64 / 1e6,
                    pct(&mut depth, 0.5),
                    pct(&mut depth, 0.95),
                    pct(&mut depth, 1.0),
                );
            }
        }
    }
}

fn state_end(state: &GameState) -> bool {
    pending_decision(state).is_none()
}

#[test]
#[ignore]
fn essai_201_clone() {
    for (scenario, players) in [(ScenarioId::SoloConquest, 1), (ScenarioId::FullConquest, 4)] {
        let cfg = ArenaConfig::new(
            scenario,
            vec![SeatSpec::Level(arcanum_core::AiLevel::Random); players],
        );
        let config = game_config(&cfg, 0);
        let mut rngs = config.rngs();
        let mut state = new_game(&config, &mut rngs)
            .iter()
            .fold(GameState::default(), apply);
        let (mut c, mut v, mut l, mut g) = (vec![], vec![], vec![], vec![]);
        let mut n = 0;
        while let Some(d) = pending_decision(&state) {
            n += 1;
            if n > 3000 {
                break;
            }
            let t = Instant::now();
            let s = std::hint::black_box(state.clone());
            c.push(t.elapsed().as_nanos());
            drop(s);
            let t = Instant::now();
            let vw = std::hint::black_box(view(&state, d.player));
            v.push(t.elapsed().as_nanos());
            let t = Instant::now();
            let legal = std::hint::black_box(legal_actions(&state, d.player));
            l.push(t.elapsed().as_nanos());
            let t = Instant::now();
            let groups = std::hint::black_box(group_actions(&vw, &legal));
            g.push(t.elapsed().as_nanos());
            let busy: Vec<usize> = groups
                .iter()
                .map(|x| x.representative)
                .filter(|&i| {
                    !matches!(
                        legal[i],
                        Action::EndTurn { .. } | Action::AnnounceEndOfRound
                    )
                })
                .collect();
            let pick = if busy.is_empty() {
                groups[0].representative
            } else {
                busy[n % busy.len()]
            };
            let events = decide(&state, d.player, &legal[pick], &mut rngs).expect("légale");
            state = events.iter().fold(state, apply);
        }
        println!(
            "{scenario:?} {players}p {n} décisions : clone p50 {} p99 {} ns ; vue p50 {} p99 {} ns ; légales p50 {} p99 {} ns ; regroupement p50 {} p99 {} ns",
            pct(&mut c, 0.5),
            pct(&mut c, 0.99),
            pct(&mut v, 0.5),
            pct(&mut v, 0.99),
            pct(&mut l, 0.5),
            pct(&mut l, 0.99),
            pct(&mut g, 0.5),
            pct(&mut g, 0.99)
        );
    }
}

#[test]
#[ignore]
fn essai_201_frontieres() {
    use std::collections::BTreeMap;
    let mut table: BTreeMap<String, [usize; 4]> = BTreeMap::new(); // [continue, cache/hasard, fin du tour, autre décideur]
    for (scenario, players) in [
        (ScenarioId::SoloConquest, 1),
        (ScenarioId::BlitzConquest, 2),
        (ScenarioId::FullConquest, 3),
        (ScenarioId::FullCooperation, 3),
        (ScenarioId::BlitzCooperation, 2),
    ] {
        for k in 0..4 {
            let cfg = ArenaConfig::new(
                scenario,
                vec![SeatSpec::Level(arcanum_core::AiLevel::Random); players],
            );
            let config = game_config(&cfg, k);
            let mut rngs = config.rngs();
            let mut state = new_game(&config, &mut rngs)
                .iter()
                .fold(GameState::default(), apply);
            let mut n = 0;
            while let Some(d) = pending_decision(&state) {
                n += 1;
                if n > 5000 {
                    break;
                }
                let me = d.player;
                let vw = view(&state, me);
                let legal = legal_actions(&state, me);
                let groups = group_actions(&vw, &legal);
                for g in &groups {
                    let a = &legal[g.representative];
                    let name = format!("{a:?}");
                    let name: String = name.chars().take_while(|c| c.is_alphanumeric()).collect();
                    let mut r = GameRngs::new(0);
                    let events = decide(&state, me, a, &mut r).expect("légale");
                    let slot = if events.iter().any(|e| matches!(e, Event::TurnEnded { .. })) {
                        2
                    } else if events.iter().any(Event::blocks_undo) {
                        1
                    } else {
                        let next = events.iter().fold(state.clone(), apply);
                        if pending_decision(&next).map(|x| x.player) == Some(me) {
                            0
                        } else {
                            3
                        }
                    };
                    table.entry(name).or_default()[slot] += 1;
                }
                let busy: Vec<usize> = groups
                    .iter()
                    .map(|x| x.representative)
                    .filter(|&i| {
                        !matches!(
                            legal[i],
                            Action::EndTurn { .. } | Action::AnnounceEndOfRound
                        )
                    })
                    .collect();
                let pick = if busy.is_empty() {
                    groups[0].representative
                } else {
                    busy[(n * 7 + k as usize) % busy.len()]
                };
                let events = decide(&state, me, &legal[pick], &mut rngs).expect("légale");
                state = events.iter().fold(state, apply);
            }
        }
    }
    for (k, v) in table {
        println!(
            "{k:28} continue {:6} caché/hasard {:5} fin-tour {:5} autre {:5}",
            v[0], v[1], v[2], v[3]
        );
    }
}
