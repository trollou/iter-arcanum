//! Essai de la spec #358 : une cité posée à côté du héros au début de la manche R, la partie continue avec d'autres poids.
//! essai_siege <avant.ron|normal> <siege.ron> <manche> <niveau> <graine> <parties>
use arcanum_core::*;
use arcanum_players::heuristic::{AiParams, HeuristicPlayer};
use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};

fn load(f: &str) -> AiParams {
    if f == "normal" {
        AiParams::embedded(AiLevel::Normal).unwrap()
    } else {
        AiParams::from_ron(&std::fs::read_to_string(f).unwrap()).unwrap()
    }
}
fn city_tile(c: BasicColor) -> TileId {
    TileId::Core(match c {
        BasicColor::Green => 5,
        BasicColor::Blue => 6,
        BasicColor::White => 7,
        BasicColor::Red => 8,
    })
}
fn beside(state: &GameState, color: BasicColor, level: u8) -> Option<(GameState, Hex)> {
    let tile = city_tile(color);
    if state.map().tiles().any(|(_, id)| id == tile) {
        return None;
    }
    for position in state.map().free_neighbor_positions() {
        let city = position.center();
        let mut next = [
            Event::TileRevealed { tile, position },
            Event::CityPlaced {
                hex: city,
                color,
                level,
            },
        ]
        .iter()
        .fold(state.clone(), apply);
        for &pile in GameContent::embedded().city_garrison(color, level) {
            let token = *next.enemy_pile(pile).first()?;
            next = apply(next, &Event::DefenderPlaced { token, hex: city });
        }
        for token in next.enemy_tokens_at(city).to_vec() {
            next = apply(next, &Event::EnemyTokenRevealed { hex: city, token });
        }
        let side = city.neighbors().into_iter().find(|&hex| {
            next.enemy_tokens_at(hex).is_empty()
                && next.map().space(hex).is_some_and(|s| {
                    MoveRules::from(TimeOfDay::Day)
                        .terrain_cost(s.terrain)
                        .is_some()
                })
        });
        if let Some(side) = side {
            return Some((
                apply(
                    next,
                    &Event::HeroFigurePlaced {
                        player: PlayerId::SOLO,
                        hex: side,
                    },
                ),
                city,
            ));
        }
    }
    None
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (before, siege) = (load(&a[0]), load(&a[1]));
    let (round, level, first, count): (u32, u8, u64, usize) = (
        a[2].parse().unwrap(),
        a[3].parse().unwrap(),
        a[4].parse().unwrap(),
        a[5].parse().unwrap(),
    );
    let next = AtomicUsize::new(0);
    let out = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    if k >= count {
                        break;
                    }
                    let seed = first + k as u64;
                    let config =
                        GameConfig::solo(seed, Scenario::solo_conquest(), Hero::ALL[k % 4]);
                    let mut rngs = config.rngs();
                    let mut state = new_game(&config, &mut rngs)
                        .iter()
                        .fold(GameState::default(), apply);
                    let mut player = HeuristicPlayer::new(seed, before.clone());
                    let mut placed: Option<Hex> = None;
                    let mut entry = (0, 0, 0);
                    let mut turns = Vec::new();
                    while let Some(d) = pending_decision(&state) {
                        if placed.is_none()
                            && state.round() == round
                            && state.tactic(d.player).is_some()
                        {
                            let color = BasicColor::ALL[k % 4];
                            let Some((s2, hex)) = beside(&state, color, level) else {
                                break;
                            };
                            state = s2;
                            placed = Some(hex);
                            let v = view(&state, d.player);
                            entry = (v.fame, v.level, v.units.len());
                            player = HeuristicPlayer::new(seed, siege.clone());
                            continue;
                        }
                        let v = view(&state, d.player);
                        let legal = legal_actions(&state, d.player);
                        player.request_with_simulator(&v, &legal, Simulator::new(&state).unwrap());
                        let i = player.poll().unwrap();
                        state = simulate(&state, d.player, &legal[i], &mut rngs).unwrap();
                        if let Some(h) = placed {
                            let t = (state.round(), state.turn());
                            if turns.last().is_none_or(|x: &((u32, u32), usize)| x.0 != t) {
                                turns.push((t, 0));
                            }
                            if state.cities()[&h].leader.is_some() {
                                break;
                            }
                        }
                    }
                    let Some(h) = placed else { continue };
                    let v = view(&state, PlayerId::SOLO);
                    out.lock().unwrap().push((
                        entry,
                        state.cities()[&h].shields.len(),
                        state.cities()[&h].leader.is_some(),
                        turns.len(),
                        v.fame,
                    ));
                }
            });
        }
    });
    let out = out.into_inner().unwrap();
    for (low, high) in [(1, 3), (4, 4), (5, 5), (6, 10)] {
        let class: Vec<_> = out
            .iter()
            .filter(|o| (low..=high).contains(&o.0.1))
            .collect();
        let n = class.len().max(1) as f64;
        println!(
            "  niveau {low}-{high} : {} parties, défenseurs {:.2}, prise {:.0} %",
            class.len(),
            class.iter().map(|o| o.1 as f64).sum::<f64>() / n,
            100. * class.iter().filter(|o| o.2).count() as f64 / n
        );
    }
    let n = out.len() as f64;
    let m = |f: &dyn Fn(&((u32, u8, usize), usize, bool, usize, u32)) -> f64| {
        out.iter().map(f).sum::<f64>() / n
    };
    println!(
        "{} {} manche {round} niveau {level} : {} parties, héros G{:.1} n{:.1} u{:.1} ; défenseurs {:.2} ; prise {:.0} % ; en {:.1} tours ; Gloire {:.1}",
        a[0],
        a[1],
        out.len(),
        m(&|o| o.0.0 as f64),
        m(&|o| o.0.1 as f64),
        m(&|o| o.0.2 as f64),
        m(&|o| o.1 as f64),
        100. * m(&|o| f64::from(u8::from(o.2))),
        out.iter().filter(|o| o.2).map(|o| o.3 as f64).sum::<f64>()
            / out.iter().filter(|o| o.2).count().max(1) as f64,
        m(&|o| o.4 as f64)
    );
}
