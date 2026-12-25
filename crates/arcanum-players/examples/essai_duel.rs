//! Essai de la spec #358 : essai_duel <a> <b> <graine> <parties> ; Conquête éclair, sièges alternés. <joueur> comme essai_cites.
#[allow(dead_code)]
#[path = "essai_cites.rs"]
mod cites;
use arcanum_core::*;
use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (first, count): (u64, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let next = AtomicUsize::new(0);
    let out = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
        let k = next.fetch_add(1, Ordering::Relaxed);
        if k >= count { break; }
        let seed = first + (k / 2) as u64;
        let mine = k % 2;
        let mut heroes = Hero::ALL.to_vec();
        heroes.rotate_left(seed as usize % 4);
        heroes.truncate(2);
        let players: Vec<Box<dyn Player>> = (0..2).map(|i| cites::player(if i == mine { &a[0] } else { &a[1] }, arcanum_players::ai_seed(seed, i))).collect();
        let config = GameConfig { heroes,
            seats: (0..2).map(|i| Seat::Ai(AiSeat { level: AiLevel::Normal, seed: arcanum_players::ai_seed(seed, i) })).collect(),
            ..GameConfig::solo(seed, Scenario::blitz_conquest(), Hero::Arythea) };
        let mut runner = GameRunner::new(config, players);
        while !matches!(runner.step(), Ok(StepOutcome::Finished) | Err(_)) {}
        let st = final_standings(runner.state());
        let me = PlayerId(mine as u8);
        let won = if st.winners.contains(&me) { 1.0 / st.winners.len() as f64 } else { 0.0 };
        let cities = runner.log().entries().iter().filter(|e| matches!(e.event, Event::CityConquered { leader, .. } if leader == me)).count();
        let row = (won, runner.state().fame(me) as f64, runner.state().fame(PlayerId(1 - mine as u8)) as f64, cities as f64);
        eprintln!("{seed} {mine} {row:?}");
        out.lock().unwrap().push(row);
    });
        }
    });
    let out = out.into_inner().unwrap();
    let n = out.len() as f64;
    let m = |f: &dyn Fn(&(f64, f64, f64, f64)) -> f64| out.iter().map(f).sum::<f64>() / n;
    println!(
        "{} contre {} : {} parties, victoires {:.0} %, Gloire {:.1} contre {:.1}, cités {:.2}",
        a[0],
        a[1],
        out.len(),
        100. * m(&|o| o.0),
        m(&|o| o.1),
        m(&|o| o.2),
        m(&|o| o.3)
    );
}
