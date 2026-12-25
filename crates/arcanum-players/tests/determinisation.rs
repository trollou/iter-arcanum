//! Spec #302 : une partie se joue jusqu'à sa fin depuis un état tiré (C7), et l'essai mesuré (A1, A2).

use std::time::{Duration, Instant};

use arcanum_core::{
    AiLevel, GameRngs, GameRunner, GameState, Player, ScenarioId, Seat, Simulator, StepOutcome,
    legal_actions, pending_decision, simulate, view,
};
use arcanum_players::arena::{ArenaConfig, SeatSpec, every_configuration, game_config};
use arcanum_players::{RandomPlayer, ai_player};

/// Plafond de coups d'une suite au hasard.
const MAX_STEPS: usize = 5_000;

/// Toutes les configurations de l'arène, interactions permises, graines à partir de 0.
fn configurations(level: AiLevel) -> Vec<ArenaConfig> {
    let mut base = ArenaConfig::new(ScenarioId::ALL[0], vec![SeatSpec::Level(level)]);
    base.interactions = true;
    base.seed = 0;
    every_configuration(level, &base)
}

fn runner(config: &ArenaConfig, game: u64) -> GameRunner {
    let config = game_config(config, game);
    let players = config
        .seats
        .iter()
        .map(|seat| match seat {
            Seat::Ai(ai) => ai_player(ai, 0) as Box<dyn Player>,
            Seat::Human => panic!("sièges automatiques"),
        })
        .collect();
    GameRunner::new(config, players)
}

fn drawn(state: &GameState, seed: u64) -> GameState {
    Simulator::new(state)
        .expect("une décision attend")
        .root()
        .determinize(seed)
}

/// Joue `state` au hasard : vrai si la partie finit avant le plafond.
fn play_on(mut state: GameState, seed: u64) -> Result<bool, String> {
    let mut rngs = GameRngs::new(seed);
    let mut player = RandomPlayer::new(seed);
    for _ in 0..MAX_STEPS {
        let Some(decision) = pending_decision(&state) else {
            return Ok(true);
        };
        let legal = legal_actions(&state, decision.player);
        player.request(&view(&state, decision.player), &legal);
        let action = player
            .poll()
            .and_then(|index| legal.get(index))
            .ok_or_else(|| format!("aucune action : {decision:?}"))?;
        state = simulate(&state, decision.player, action, &mut rngs)
            .map_err(|error| format!("{action:?} : {error}"))?;
    }
    Ok(false)
}

// C7 — Dans chaque scénario et à chaque nombre de joueurs, un état tiré en pleine partie se joue
// jusqu'à la fin.
#[test]
fn drawn_game_can_be_finished() {
    for config in configurations(AiLevel::Random) {
        let mut runner = runner(&config, 0);
        // Une décision en pleine partie, au-delà de la mise en place.
        for step in 0.. {
            if step >= 60 && pending_decision(runner.state()).is_some() {
                break;
            }
            let outcome = runner.step().expect("partie jouable");
            assert_ne!(outcome, StepOutcome::Finished, "{:?}", config.scenario);
        }
        let state = runner.state();
        let finished = play_on(drawn(state, 1), 1);
        assert_eq!(
            finished,
            Ok(true),
            "{:?} à {}",
            config.scenario,
            config.seats.len()
        );
    }
}

/// Ce que l'essai compte sur une série de parties.
#[derive(Default)]
struct Trial {
    states: u32,
    time: Duration,
    played: u32,
    finished: u32,
    gaps: Vec<String>,
}

impl Trial {
    /// Un état tiré de `state` : C1, C2, et de temps en temps C7.
    fn check(&mut self, state: &GameState, name: &str, step: u64) {
        let Some(simulator) = Simulator::new(state) else {
            return;
        };
        let player = simulator.root().player();
        let start = Instant::now();
        let draw = simulator.root().determinize(step);
        self.time += start.elapsed();
        self.states += 1;
        let mut check = |what: &str, holds: bool| {
            if !holds {
                self.gaps.push(format!("{name}, coup {step} : {what}"));
            }
        };
        check("vue", view(&draw, player) == view(state, player));
        check(
            "actions légales",
            legal_actions(&draw, player) == legal_actions(state, player),
        );
        check("fuite", drawn(&draw, 7) == drawn(state, 7));
        if step.is_multiple_of(97) {
            let end = play_on(draw, step);
            check(&format!("suite {end:?}"), end.is_ok());
            self.played += 1;
            self.finished += u32::from(end == Ok(true));
        }
    }

    fn play(&mut self, config: &ArenaConfig, game: u64) {
        let name = format!(
            "{:?} à {}, partie {game}",
            config.scenario,
            config.seats.len()
        );
        let mut runner = runner(config, game);
        for step in 0.. {
            self.check(runner.state(), &name, step);
            if runner.step().expect("partie jouable") == StepOutcome::Finished {
                return;
            }
        }
    }
}

// A1, A2 — À lancer seul, pour le temps :
// `cargo test --release -p arcanum-players --test determinisation -- --ignored --nocapture`.
#[test]
#[ignore = "essai mesuré de la spec #302 (A1, A2), plusieurs minutes"]
fn every_decision_can_be_drawn() {
    for (level, games) in [(AiLevel::Random, 5), (AiLevel::Normal, 1)] {
        let mut trial = Trial::default();
        for config in configurations(level) {
            for game in 0..games {
                trial.play(&config, game);
            }
        }
        let mean = trial.time / trial.states;
        println!(
            "{level:?} : {} états tirés, {} écarts, {mean:?} par tirage ; {} suites finies sur {}",
            trial.states,
            trial.gaps.len(),
            trial.finished,
            trial.played
        );
        assert!(trial.gaps.is_empty(), "{:#?}", trial.gaps);
        assert!(mean < Duration::from_micros(50), "{mean:?}");
    }
}
