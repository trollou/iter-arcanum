//! Essai #387 : `comparer FICHIER normal|hard SHARD SHARDS` rejoue chaque tour du joueur 0 par l'ordinateur,
//! depuis la même position, et montre les deux tours côte à côte.
use arcanum_core::*;
use serde_json::Value;
const KEPT: [&str; 17] = [
    "HeroMoved",
    "Explored",
    "TileRevealed",
    "CombatStarted",
    "AssaultStarted",
    "EnemiesDefeated",
    "SiteConquered",
    "CityConquered",
    "UnitRecruited",
    "WoundsTaken",
    "WoundsHealed",
    "AdventureSiteEntered",
    "InteractionStarted",
    "SpellBought",
    "AdvancedActionBought",
    "RoundEnded",
    "DamageAssignedToUnit",
];
fn show(who: &str, events: &[Value], fame: i64) {
    let lines: Vec<String> = events
        .iter()
        .filter_map(|v| {
            let (k, b) = v.as_object()?.iter().next()?;
            KEPT.contains(&k.as_str()).then(|| {
                format!(
                    "{k}{}",
                    b.to_string().replace('"', "").replace("player:0,", "")
                )
            })
        })
        .collect();
    println!("{who} [+{fame}] {}", lines.join(" | "));
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let level = if args[2] == "hard" {
        AiLevel::Hard
    } else {
        AiLevel::Normal
    };
    let (shard, shards): (usize, usize) = (args[3].parse().unwrap(), args[4].parse().unwrap());
    let game = arcanum_persistance::load(std::path::Path::new(&args[1])).unwrap();
    let all: Vec<Value> = game
        .events
        .iter()
        .map(|e| serde_json::to_value(&e.event).unwrap())
        .collect();
    let mine = |v: &Value| v["TurnStarted"]["player"] == 0;
    let starts: Vec<usize> = (0..all.len()).filter(|&n| mine(&all[n])).collect();
    let fame = |evs: &[Value]| -> i64 {
        evs.iter()
            .map(|v| {
                v["EnemiesDefeated"]["fame"].as_i64().unwrap_or(0)
                    + v["FameGained"]["amount"].as_i64().unwrap_or(0)
            })
            .sum()
    };
    for (k, &start) in starts
        .iter()
        .enumerate()
        .filter(|(k, _)| k % shards == shard)
    {
        let decision = game.events[start].decision;
        let mut cut = game.clone();
        cut.events.retain(|e| e.decision <= decision);
        let players: Vec<Box<dyn Player>> =
            vec![arcanum_players::ai_player(&AiSeat { level, seed: 7 }, 0) as Box<dyn Player>];
        let mut runner = cut.resume(players).unwrap();
        let from = runner.log().entries().len();
        let at = (runner.state().round(), runner.state().turn());
        for _ in 0..200_000 {
            match runner.step() {
                Ok(StepOutcome::Finished) | Err(_) => break,
                Ok(StepOutcome::Waiting { .. }) => {
                    std::thread::sleep(std::time::Duration::from_millis(1))
                }
                _ => {}
            }
            if (runner.state().round(), runner.state().turn()) != at {
                break;
            }
        }
        let theirs: Vec<Value> = runner.log().entries()[from..]
            .iter()
            .map(|e| serde_json::to_value(&e.event).unwrap())
            .collect();
        let end = starts.get(k + 1).copied().unwrap_or(all.len());
        println!("### {k:02} M{} T{}", at.0, at.1);
        show("CLAUDE", &all[from..end], fame(&all[from..end]));
        show(&args[2], &theirs, fame(&theirs));
    }
}
