use arcanum_core::*;
use arcanum_players::heuristic::*;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let params = AiParams::from_ron(&std::fs::read_to_string(&a[0]).unwrap()).unwrap();
    let seed: u64 = a[1].parse().unwrap();
    let config = GameConfig {
        ..GameConfig::solo(
            seed,
            Scenario::solo_conquest(),
            Hero::ALL[seed as usize % 4],
        )
    };
    let mut rngs = config.rngs();
    let mut state = new_game(&config, &mut rngs)
        .iter()
        .fold(GameState::default(), apply);
    let mut player = HeuristicPlayer::new(seed, params.clone());
    let mut last = (0, 0);
    while let Some(d) = pending_decision(&state) {
        let v = view(&state, d.player);
        let legal = legal_actions(&state, d.player);
        let t = (v.round, v.turn);
        let near: Option<Hex> = v.figure.and_then(|f| {
            v.cities
                .iter()
                .find(|(h, c)| c.leader.is_none() && h.is_adjacent(f))
                .map(|(h, _)| *h)
        });
        if let Some(city) = near
            && t != last
            && v.tactic.is_some()
        {
            last = t;
            println!(
                "M{} T{} n{} arm{} unités {:?}\n  main {:?}\n  cité {:?} {:?} cachés {:?}",
                t.0,
                t.1,
                v.level,
                v.armor,
                v.units
                    .iter()
                    .map(|u| (u.card.unit, u.ready, u.is_wounded()))
                    .collect::<Vec<_>>(),
                v.hand
                    .iter()
                    .map(|c| format!("{:?}", c.card()))
                    .collect::<Vec<_>>(),
                v.cities[&city].color,
                v.enemy_tokens
                    .get(&city)
                    .map(|t| t.iter().map(|t| t.enemy()).collect::<Vec<_>>()),
                v.face_down_defenders.get(&city)
            );
            let sim = Simulator::new(&state).unwrap();
            for line in plan_lines(sim.root(), &params, &[], &Interrupt::default())
                .iter()
                .take(4)
            {
                println!(
                    "   {:.1} {:?}",
                    line.value,
                    line.actions
                        .iter()
                        .map(|a| format!("{a:?}").chars().take(60).collect::<String>())
                        .collect::<Vec<_>>()
                );
            }
        }
        player.request_with_simulator(&v, &legal, Simulator::new(&state).unwrap());
        let i = player.poll().unwrap();
        state = simulate(&state, d.player, &legal[i], &mut rngs).unwrap();
    }
}
