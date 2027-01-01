//! Maquette #442 : peut-on révéler toute la pioche, selon la forme, les tuiles et l'orientation ?
//! cargo run --release -p arcanum-core --example plateau
use arcanum_core::*;
use std::collections::BTreeSet;

fn walk(map: &Map) -> BTreeSet<Hex> {
    let mut seen = BTreeSet::from([Hex::ORIGIN]);
    let mut todo = vec![Hex::ORIGIN];
    while let Some(hex) = todo.pop() {
        for next in hex.neighbors() {
            let open = map.space(next).is_some_and(|s| {
                !matches!(s.terrain, Terrain::Lake | Terrain::Mountain | Terrain::Sea)
                    || matches!(s.feature, Some(Feature::Site(Site::City(_))))
            });
            if open && seen.insert(next) {
                todo.push(next);
            }
        }
    }
    seen
}

/// (bloqué, une tuile de cité bloquée ou inaccessible, tuiles restantes)
fn game(scenario: Scenario, seed: u64, compact: bool) -> (bool, bool, usize) {
    let config = GameConfig::solo(seed, scenario, Hero::Arythea);
    let mut rngs = GameRngs::new(seed);
    let mut map = Map::new();
    let mut deck = Vec::new();
    for event in new_game(&config, &mut rngs) {
        match event {
            Event::TilePlaced { tile, position } => map.place(tile, position).unwrap(),
            Event::TileDeckFormed { order } => deck = order,
            Event::TileRevealed { tile, position } => {
                map.place(tile, position).unwrap();
                deck.retain(|t| *t != tile);
            }
            Event::TileRotated { position, rotation } => map.rotate(position, rotation),
            _ => {}
        }
    }
    // Hasard simple et reproductible, propre à l'essai.
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut pick = |n: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 16) as usize % n
    };
    let shape = scenario.shape();
    while let Some(&tile) = deck.first() {
        let next = if tile.kind() == TileKind::Core {
            NextTile::Core
        } else {
            NextTile::Countryside
        };
        let mut spots: Vec<TilePosition> = walk(&map)
            .into_iter()
            .flat_map(|hex| free_positions_touching(&map, hex))
            .filter(|p| placement(&map, shape, *p, next) == Placement::Allowed)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        if spots.is_empty() {
            return (true, deck.iter().any(|t| t.is_city()), deck.len());
        }
        if compact {
            let near = |p: &TilePosition| {
                p.neighbors()
                    .iter()
                    .filter(|n| map.tile_at(**n).is_some())
                    .count()
            };
            let best = spots.iter().map(near).max().unwrap();
            spots.retain(|p| near(p) == best);
        }
        let position = spots[pick(spots.len())];
        map.place(tile, position).unwrap();
        if scenario.random_rotation() {
            map.rotate(position, pick(6) as u8);
        }
        deck.remove(0);
    }
    let reached = walk(&map);
    let shut = map
        .tiles()
        .any(|(p, t)| t.is_city() && !reached.contains(&p.center()));
    (false, shut, 0)
}

fn main() {
    let n: u64 = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(1000);
    let base = Scenario::solo_conquest();
    let shapes = [
        ("en coin", MapShape::StandardWedge),
        ("3 col.", MapShape::Open(Columns::Three)),
        ("4 col.", MapShape::Open(Columns::Four)),
        ("5 col.", MapShape::Open(Columns::Five)),
    ];
    let only = std::env::args().nth(2);
    println!(
        "forme | campagne | sans cité | cités | bloqué au hasard : droit, tourné | bloqué compact : droit, tourné | cité fermée au hasard : droit, tourné"
    );
    for (name, shape) in shapes {
        if only.as_deref().is_some_and(|only| only != name) {
            continue;
        }
        for (c, r, v) in [
            (5, 1, 2),
            (5, 4, 4),
            (6, 0, 1),
            (6, 1, 2),
            (6, 4, 4),
            (7, 2, 2),
            (11, 4, 4),
        ] {
            let scenario = base
                .with_shape(shape)
                .with_tile_changes([c - 7, r - 2, v - 2]);
            let rate = |rotated: bool, compact: bool| {
                let s = if rotated {
                    scenario.with_random_rotation()
                } else {
                    scenario
                };
                let (mut stuck, mut shut) = (0, 0);
                for seed in 0..n {
                    let (a, b, _) = game(s, seed, compact);
                    stuck += u32::from(a);
                    shut += u32::from(b);
                }
                (
                    100.0 * f64::from(stuck) / n as f64,
                    100.0 * f64::from(shut) / n as f64,
                )
            };
            let (a, b) = (rate(false, false), rate(true, false));
            let (x, y) = (rate(false, true), rate(true, true));
            println!(
                "{name} | {c} | {r} | {v} | {:.1} {:.1} | {:.1} {:.1} | {:.1} {:.1}",
                a.0, b.0, x.0, y.0, a.1, b.1
            );
        }
    }
}
