//! Maquette de la spec #302 : essai de faisabilité et mesure de coût. À lancer par
//! `cargo test --release -p arcanum-players --test essai_determinisation -- --ignored --nocapture`.

use std::collections::BTreeMap;
use std::time::Instant;

use arcanum_core::{
    AiLevel, GameRngs, GameRunner, GameState, Player, PlayerId, Seat, Simulator, StepOutcome,
    legal_actions, pending_decision, simulate, view,
};
use arcanum_players::arena::{ArenaConfig, SeatSpec, every_configuration, game_config};
use arcanum_players::{RandomPlayer, ai_player};

fn redrawn(state: &GameState, seed: u64) -> GameState {
    Simulator::new(state).unwrap().root().determinize(seed)
}

/// Les champs de la vue qui diffèrent.
fn differing(a: &arcanum_core::PlayerView, b: &arcanum_core::PlayerView) -> String {
    let fields = |v| match serde_json::to_value(v).unwrap() {
        serde_json::Value::Object(map) => map,
        _ => unreachable!(),
    };
    let (a, b) = (fields(a), fields(b));
    let names: Vec<&str> = a
        .iter()
        .filter(|(k, v)| b.get(*k) != Some(v))
        .map(|(k, _)| k.as_str())
        .collect();
    names.join(", ")
}

/// Joue l'état tiré au hasard jusqu'à la fin de partie ou au plafond.
fn play_on(mut state: GameState, seed: u64, cap: usize) -> Result<(usize, bool), String> {
    let mut rngs = GameRngs::new(seed);
    let mut player = RandomPlayer::new(seed);
    for n in 0..cap {
        let Some(decision) = pending_decision(&state) else {
            return Ok((n, true));
        };
        let legal = legal_actions(&state, decision.player);
        player.request(&view(&state, decision.player), &legal);
        let index = player.poll().ok_or("aucune action")?;
        state = simulate(&state, decision.player, &legal[index], &mut rngs)
            .map_err(|e| format!("{:?} : {e}", legal[index]))?;
    }
    Ok((cap, false))
}

#[test]
#[ignore = "essai de faisabilité de la spec #302"]
fn essai() {
    let games: u64 = std::env::var("PARTIES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5);
    let mut base = ArenaConfig::new(
        arcanum_core::ScenarioId::ALL[0],
        vec![SeatSpec::Level(AiLevel::Random)],
    );
    let level = match std::env::var("NIVEAU").as_deref() {
        Ok("normal") => AiLevel::Normal,
        _ => AiLevel::Random,
    };
    // Compétences et sorts contre les autres joueurs (spec #206).
    base.interactions = std::env::var("INTERACTIONS").is_ok();
    // `MORCEAU=2/4` : la deuxième de quatre parts des configurations, pour lancer en parallèle.
    let (part, parts) = std::env::var("MORCEAU").ok().map_or((1, 1), |v| {
        let (part, parts) = v.split_once('/').unwrap();
        (
            part.parse::<usize>().unwrap(),
            parts.parse::<usize>().unwrap(),
        )
    });
    let mut shown = 0u64;
    let mut bad: BTreeMap<String, usize> = BTreeMap::new();
    let (mut states, mut changed, mut nanos, mut clone_nanos) = (0u64, 0u64, 0u128, 0u128);
    let (mut continued, mut finished, mut steps) = (0u64, 0u64, 0usize);
    for (index, config) in every_configuration(level, &base).into_iter().enumerate() {
        if index % parts != part - 1 {
            continue;
        }
        let (mut here, mut wrong) = (0u64, 0u64);
        for game in 0..games {
            let game = game_config(&config, game);
            let players: Vec<Box<dyn Player>> = game
                .seats
                .iter()
                .map(|seat| match seat {
                    Seat::Ai(ai) => ai_player(ai, 0) as Box<dyn Player>,
                    Seat::Human => unreachable!(),
                })
                .collect();
            let mut runner = GameRunner::new(game, players);
            for n in 0u64..5_000 {
                let state = runner.state();
                if let Some(decision) = pending_decision(state) {
                    let player: PlayerId = decision.player;
                    let start = Instant::now();
                    let copy = state.clone();
                    clone_nanos += start.elapsed().as_nanos();
                    drop(copy);
                    let sim = Simulator::new(state).unwrap();
                    let start = Instant::now();
                    let a = sim.root().determinize(n);
                    nanos += start.elapsed().as_nanos();
                    let mut note = |what: &str, ok: bool| {
                        if !ok {
                            wrong += 1;
                            *bad.entry(what.to_string()).or_default() += 1;
                        }
                    };
                    let (seen, expected) = (view(&a, player), view(state, player));
                    if seen != expected {
                        note(&format!("vue ({})", differing(&seen, &expected)), false);
                    }
                    note(
                        "légales",
                        legal_actions(&a, player) == legal_actions(state, player),
                    );
                    // Une main montrée (Lecture d'esprit) reste celle de son joueur.
                    for hand in state.shown_hands() {
                        let stays = |s: &GameState| {
                            hand.cards
                                .iter()
                                .filter(|c| s.hand(hand.player).contains(c))
                                .count()
                        };
                        shown += 1;
                        note("main montrée", stays(&a) == stays(state));
                    }
                    // Aucune fuite : retirer d'un état déjà tiré ou du vrai donne le même état.
                    let direct = redrawn(state, 7);
                    note("fuite", redrawn(&a, 7) == direct);
                    changed += u64::from(a != *state);
                    states += 1;
                    here += 1;
                    if n % 97 == 0 {
                        continued += 1;
                        match play_on(a, n, 5_000) {
                            Ok((played, end)) => {
                                steps += played;
                                finished += u64::from(end);
                            }
                            Err(error) => note(&format!("suite {error}"), false),
                        }
                    }
                }
                if runner.step().unwrap() == StepOutcome::Finished {
                    break;
                }
            }
        }
        println!(
            "{:?} {} joueur(s) : {here} états, {wrong} écarts",
            config.scenario,
            config.seats.len()
        );
    }
    println!(
        "{states} états, {changed} changés ; tirage {} ns, copie seule {} ns",
        nanos / u128::from(states),
        clone_nanos / u128::from(states)
    );
    println!("{continued} suites jouées, {finished} finies, {steps} coups");
    println!("{shown} mains montrées vérifiées");
    println!("écarts : {bad:#?}");
}

/// Places connues : un sort acheté reste sur le deck, une main montrée reste en main, un mélange
/// fait tout oublier.
#[test]
#[ignore = "essai de faisabilité de la spec #302"]
fn places_connues() {
    use arcanum_core::{CardId, CommonCard, Event, Offer, apply, new_game};
    let base = ArenaConfig::new(
        arcanum_core::ScenarioId::FullConquest,
        vec![SeatSpec::Level(AiLevel::Random); 2],
    );
    let config = game_config(&base, 0);
    let state = new_game(&config, &mut config.rngs())
        .iter()
        .fold(GameState::default(), apply);
    let me = pending_decision(&state).unwrap().player;
    let other = PlayerId(1 - me.0);
    let CommonCard::Deed(spell) = state.offer(Offer::Spells)[0] else {
        unreachable!()
    };
    let bought = apply(
        state.clone(),
        &Event::SpellBought {
            player: me,
            card: spell,
            cost: 0,
        },
    );
    let tops = |state: &GameState| -> Vec<CardId> {
        (0..40)
            .map(|seed| redrawn(state, seed).deck(me)[0])
            .collect()
    };
    assert!(tops(&bought).iter().all(|&top| top == spell));
    let order = bought.deck(me).to_vec();
    let mixed = apply(bought, &Event::DeckReshuffled { player: me, order });
    assert!(tops(&mixed).iter().any(|&top| top != spell));

    let hand = state.hand(other).to_vec();
    let hands = |state: &GameState| {
        (0..40)
            .filter(|&s| redrawn(state, s).hand(other) == hand)
            .count()
    };
    assert!(hands(&state) < 5);
    let shown = Event::HandRevealed {
        by: me,
        player: other,
        cards: hand.clone(),
    };
    assert_eq!(hands(&apply(state, &shown)), 40);
}
