//! Essai #387 : l'examen. `examen FICHIER normal|hard GRAINE tour IDX...` place l'ordinateur au début de ces
//! tours du joueur 0 ; `examen FICHIER normal|hard GRAINE pas IDX` le place après chaque décision de ce tour,
//! avec la note de Normal et sa meilleure suite.
use arcanum_core::*;
use arcanum_players::heuristic::{AiParams, note, plan_lines, prospect, turn_end_note};
use serde_json::Value;

const KEPT: [&str; 6] = [
    "CombatStarted",
    "EnemiesDefeated",
    "SiteConquered",
    "CityConquered",
    "WoundsTaken",
    "DamageAssignedToUnit",
];

fn json(events: impl Iterator<Item = Event>) -> Vec<Value> {
    events.map(|e| serde_json::to_value(&e).unwrap()).collect()
}

fn summary(events: &[Value]) -> String {
    let fame: i64 = events
        .iter()
        .map(|v| {
            v["EnemiesDefeated"]["fame"].as_i64().unwrap_or(0)
                + v["FameGained"]["amount"].as_i64().unwrap_or(0)
        })
        .sum();
    let kept: Vec<String> = events
        .iter()
        .filter_map(|v| {
            let (k, b) = v.as_object()?.iter().next()?;
            KEPT.contains(&k.as_str())
                .then(|| format!("{k}{}", b.to_string().replace(['"', ' '], "").replace("player:0,", "")))
        })
        .collect();
    let has = |k: &str| events.iter().any(|v| !v[k].is_null());
    let taken = if has("CityConquered") {
        "CITE"
    } else if has("SiteConquered") {
        "SITE"
    } else {
        "-"
    };
    format!("{taken} +{fame} {}", kept.join(" | "))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let level = if args[2] == "hard" { AiLevel::Hard } else { AiLevel::Normal };
    let seed: u64 = args[3].parse().unwrap();
    let steps = args[4] == "pas";
    let game = arcanum_persistance::load(std::path::Path::new(&args[1])).unwrap();
    let all = json(game.events.iter().map(|e| e.event.clone()));
    let starts: Vec<usize> = (0..all.len())
        .filter(|&n| all[n]["TurnStarted"]["player"] == 0)
        .collect();
    if args[4] == "suite" {
        // `suite IDX CHANCE...` : l'ordinateur finit la partie depuis ce tour, un autre hasard à chaque fois.
        let decision = game.events[starts[args[5].parse::<usize>().unwrap()]].decision;
        for arg in &args[6..] {
            let luck: u128 = arg.parse().unwrap();
            let mut cut = game.clone();
            cut.events.retain(|e| e.decision <= decision);
            for position in cut.rng_positions.values_mut() {
                *position += 1000 * luck;
            }
            let players: Vec<Box<dyn Player>> =
                vec![arcanum_players::ai_player(&AiSeat { level, seed: seed + luck as u64 }, 0) as Box<dyn Player>];
            let mut runner = cut.resume(players).unwrap();
            let round = runner.state().round();
            loop {
                match runner.step() {
                    Ok(StepOutcome::Finished) | Err(_) => break,
                    Ok(StepOutcome::Waiting { .. }) => {
                        std::thread::sleep(std::time::Duration::from_millis(1))
                    }
                    _ => {}
                }
            }
            let state = runner.state();
            let cities = json(runner.log().entries().iter().map(|e| e.event.clone()))
                .iter()
                .filter(|v| !v["CityConquered"].is_null())
                .count();
            println!(
                "{} M{round} chance {luck} score {} cités {cities}",
                args[1].rsplit('/').next().unwrap(),
                final_score(state, PlayerId::SOLO).total()
            );
            if std::env::var("EX_TOURS").is_ok() {
                println!("  {}", serde_json::to_string(&format!("{:?}", final_score(state, PlayerId::SOLO))).unwrap());
                println!("  MOI {:?}", {
                    let end = game.clone().resume(vec![]).unwrap();
                    final_score(end.state(), PlayerId::SOLO)
                });
                let events = json(runner.log().entries().iter().map(|e| e.event.clone()));
                let mut begins: Vec<usize> = (0..events.len())
                    .filter(|&n| events[n]["TurnStarted"]["player"] == 0)
                    .collect();
                begins.push(events.len());
                let idx: usize = args[5].parse().unwrap();
                for pair in begins[idx..].windows(2) {
                    let chunk = &events[pair[0]..pair[1]];
                    let extra: Vec<String> = chunk.iter().filter_map(|v| {
                        let (k, b) = v.as_object()?.iter().next()?;
                        ["RoundEnded", "RoundStarted", "UnitRecruited", "TileRevealed", "HeroMoved", "SpellBought", "AdvancedActionBought", "EndOfRoundAnnounced"].contains(&k.as_str()).then(|| if k == "HeroMoved" { "pas".into() } else { format!("{k}{}", b.to_string().replace(['"', ' '], "")).chars().take(60).collect::<String>() })
                    }).collect();
                    let cards = chunk.iter().filter(|v| !v["CardPlayed"].is_null()).count();
                    println!("   · cartes {cards} {} || {}", summary(chunk), extra.join(" "));
                }
            }
        }
        return;
    }
    let params = AiParams::embedded(AiLevel::Normal).unwrap();
    for arg in &args[5..] {
        let k: usize = arg.parse().unwrap();
        let start = starts[k];
        let end = starts.get(k + 1).copied().unwrap_or(all.len());
        let first = game.events[start].decision;
        let mut decisions = vec![first];
        if steps {
            decisions.extend(game.events[start..end].iter().map(|e| e.decision));
            decisions.dedup();
            decisions.pop();
        }
        for decision in decisions {
            let mut cut = game.clone();
            cut.events.retain(|e| e.decision <= decision);
            let players: Vec<Box<dyn Player>> =
                vec![arcanum_players::ai_player(&AiSeat { level, seed }, 0) as Box<dyn Player>];
            let mut runner = cut.resume(players).unwrap();
            let from = runner.log().entries().len();
            if steps {
                let done = json(
                    game.events.iter().filter(|e| e.decision == decision).map(|e| e.event.clone()),
                );
                let line: String = done.iter().map(|v| v.to_string().replace("\"player\":0,", "")).collect();
                println!("== {decision} {}", line.chars().take(200).collect::<String>());
                if let Some(sim) = Simulator::new(runner.state()) {
                    let view = sim.root().view();
                    println!(
                        "   note {:.1} fin {:.1} suite {:?}",
                        note(&view, &params),
                        turn_end_note(&view, &params),
                        prospect(&view, &params)
                    );
                    if sim.root().legal_actions().len() > 1 {
                        for l in plan_lines(sim.root(), &params, &[], &Interrupt::default()).iter().take(2) {
                            let acts = format!("{:?}", l.actions);
                            println!("   {:.1} ({}) {}", l.value, l.actions.len(), acts.chars().take(300).collect::<String>());
                        }
                    }
                }
            }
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
            let theirs = json(runner.log().entries()[from..].iter().map(|e| e.event.clone()));
            if !steps {
                println!("{k:02} M{} T{} MOI {}", at.0, at.1, summary(&all[from..end]));
            }
            println!("{k:02} M{} T{} {} g{seed} {}", at.0, at.1, args[2], summary(&theirs));
        }
    }
}
