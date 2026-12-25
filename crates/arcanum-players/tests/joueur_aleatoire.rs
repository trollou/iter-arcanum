//! Spec #200 : le joueur aléatoire, le joueur d'un siège automatique et le fil de réflexion
//! (C4, C5, C7, C10) ; la C8 est la série courte de l'arène (spec #299, C12).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use arcanum_core::{
    Action, AiLevel, AiSeat, GameConfig, GameRunner, GameState, Hero, Player, PlayerId, PlayerView,
    Scenario, ScenarioId, Seat, Simulator, StepOutcome, apply, new_game, view,
};
use arcanum_players::{RandomPlayer, Threaded, ai_player};

// État posé de l'assaut coopératif (spec #197), partagé avec les tests d'arcanum-core.
#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;
#[path = "../../arcanum-core/tests/cooperatif/mod.rs"]
mod cooperatif;

/// Plafond de décisions d'une partie du joueur aléatoire (C8).
const MAX_DECISIONS: usize = 5_000;

fn ai_seat(seed: u64) -> AiSeat {
    AiSeat {
        level: AiLevel::Random,
        seed,
    }
}

/// Une vue quelconque, pour les demandes des tests unitaires du joueur.
fn some_view() -> PlayerView {
    let config = GameConfig::solo(1, Scenario::first_reconnaissance(), Hero::Arythea);
    let state = new_game(&config, &mut config.rngs())
        .iter()
        .fold(GameState::default(), apply);
    view(&state, PlayerId::SOLO)
}

fn end_turn() -> Action {
    Action::EndTurn {
        discard: Vec::new(),
        reclaim: None,
        glade: None,
        steady_tempo: false,
    }
}

/// Une partie dont chaque siège est automatique, sièges inscrits dans la configuration.
fn config(seed: u64, scenario: ScenarioId, players: usize) -> GameConfig {
    GameConfig {
        heroes: Hero::ALL[..players].to_vec(),
        seats: (0..players as u64)
            .map(|i| Seat::Ai(ai_seat(10 * seed + i)))
            .collect(),
        ..GameConfig::solo(seed, Scenario::of(scenario), Hero::Arythea)
    }
}

fn ai_players(config: &GameConfig) -> Vec<Box<dyn Player>> {
    config
        .seats
        .iter()
        .map(|seat| match seat {
            Seat::Ai(ai) => ai_player(ai, 0) as Box<dyn Player>,
            Seat::Human => panic!("sièges automatiques seulement"),
        })
        .collect()
}

/// Joue la partie jusqu'à sa fin ; le nombre de décisions, ou l'erreur.
fn play_out(runner: &mut GameRunner) -> Result<usize, String> {
    let mut decisions = 0;
    loop {
        match runner.step().map_err(|error| error.to_string())? {
            StepOutcome::Finished => return Ok(decisions),
            StepOutcome::Advanced => decisions += 1,
            StepOutcome::Waiting { player } => {
                return Err(format!("{player:?} n'a pas répondu"));
            }
        }
        if decisions > MAX_DECISIONS {
            return Err(format!("plus de {MAX_DECISIONS} décisions"));
        }
    }
}

// Spec #200, C4 : sans y être forcé, le joueur aléatoire ne finit ni son tour ni la manche.
#[test]
fn random_avoids_ending_turn_when_possible() {
    let view = some_view();
    let legal = [
        end_turn(),
        Action::AnnounceEndOfRound,
        Action::Interact,
        Action::StartCombat,
    ];
    let mut player = RandomPlayer::new(3);
    let mut seen = [false; 4];
    for _ in 0..1_000 {
        player.request(&view, &legal);
        let pick = player.poll().expect("réponse immédiate");
        assert!(pick >= 2, "fin de tour ou de manche choisie : {pick}");
        seen[pick] = true;
    }
    assert!(
        seen[2] && seen[3],
        "le tirage est uniforme entre les autres"
    );
}

// Spec #200, C4 : avec seulement des fins de tour, il en choisit une.
#[test]
fn random_ends_turn_when_forced() {
    let view = some_view();
    let legal = [
        end_turn(),
        Action::EndTurn {
            discard: Vec::new(),
            reclaim: None,
            glade: None,
            steady_tempo: true,
        },
    ];
    let mut player = RandomPlayer::new(3);
    let mut seen = [false; 2];
    for _ in 0..100 {
        player.request(&view, &legal);
        seen[player.poll().expect("réponse immédiate")] = true;
    }
    assert_eq!(seen, [true, true]);
}

// Spec #200, C5 : même configuration, même partie jouée.
#[test]
fn random_games_are_reproducible() {
    let config = config(3, ScenarioId::BlitzConquest, 2);
    let logs: Vec<_> = (0..2)
        .map(|_| {
            let mut runner = GameRunner::new(config.clone(), ai_players(&config));
            play_out(&mut runner).expect("partie finie");
            runner.log().clone()
        })
        .collect();
    assert!(logs[0].len() > 100, "une vraie partie : {}", logs[0].len());
    assert_eq!(logs[0], logs[1]);
}

/// Un joueur de test qui ne répond qu'une fois le signal donné, et dit quand il est détruit.
struct Waiting {
    go: Arc<AtomicBool>,
    dropped: Arc<AtomicBool>,
    asked: bool,
}

impl Player for Waiting {
    fn request(&mut self, _view: &PlayerView, _legal_actions: &[Action]) {
        self.asked = true;
    }

    fn poll(&mut self) -> Option<usize> {
        (self.asked && self.go.load(Ordering::SeqCst)).then_some(1)
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        self.dropped.store(true, Ordering::SeqCst);
    }
}

// Spec #200, C7 : `poll` ne bloque jamais ; détruit, l'adaptateur arrête son fil.
#[test]
fn threaded_player_never_blocks() {
    let go = Arc::new(AtomicBool::new(false));
    let dropped = Arc::new(AtomicBool::new(false));
    let mut player = Threaded::new(Box::new(Waiting {
        go: Arc::clone(&go),
        dropped: Arc::clone(&dropped),
        asked: false,
    }));
    player.request(&some_view(), &[end_turn(), Action::Interact]);
    for _ in 0..20 {
        assert_eq!(player.poll(), None, "le joueur réfléchit encore");
        std::thread::sleep(Duration::from_millis(1));
    }
    go.store(true, Ordering::SeqCst);
    let deadline = Instant::now() + Duration::from_secs(5);
    let choice = loop {
        if let Some(choice) = player.poll() {
            break choice;
        }
        assert!(Instant::now() < deadline, "aucune réponse");
        std::thread::yield_now();
    };
    assert_eq!(choice, 1);
    drop(player);
    assert!(dropped.load(Ordering::SeqCst), "le fil s'est arrêté");
}

/// Un joueur qui calcule sans répondre tant que sa demande a cours, comme une longue recherche.
struct Thinking {
    started: Arc<AtomicBool>,
}

impl Player for Thinking {
    fn request(&mut self, _view: &PlayerView, _legal_actions: &[Action]) {}

    fn poll(&mut self) -> Option<usize> {
        Some(0)
    }

    fn simulates(&self) -> bool {
        true
    }

    fn request_with_simulator(
        &mut self,
        _view: &PlayerView,
        _legal_actions: &[Action],
        simulator: Simulator,
    ) {
        self.started.store(true, Ordering::SeqCst);
        // Borne : un signal jamais levé fait échouer le test au lieu de le bloquer.
        let end = Instant::now() + Duration::from_secs(3);
        while !simulator.interrupt().raised() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

// Spec #303, C8 : une longue réflexion s'arrête en moins de 100 ms à la fermeture de la partie, à un
// retour en arrière, et devant une demande plus récente ; sa réponse est ignorée. La meilleure de cinq
// mesures : une machine de CI chargée peut suspendre un fil plus de 100 ms.
#[test]
fn long_thinking_is_interrupted() {
    let config = GameConfig::solo(1, Scenario::first_reconnaissance(), Hero::Arythea);
    let state = new_game(&config, &mut config.rngs())
        .iter()
        .fold(GameState::default(), apply);
    let once = |stop: fn(Threaded)| {
        let started = Arc::new(AtomicBool::new(false));
        let mut player = Threaded::new(Box::new(Thinking {
            started: Arc::clone(&started),
        }));
        let simulator = Simulator::new(&state).expect("décision");
        player.request_with_simulator(&some_view(), &[end_turn()], simulator);
        while !started.load(Ordering::SeqCst) {
            std::thread::yield_now();
        }
        let start = Instant::now();
        stop(player);
        start.elapsed()
    };
    let limit = Duration::from_millis(100);
    let stopped = |stop: fn(Threaded)| {
        let mut best = Duration::MAX;
        for _ in 0..5 {
            best = best.min(once(stop));
            if best < limit {
                break;
            }
        }
        best
    };
    let closed = stopped(drop);
    assert!(closed < limit, "{closed:?}");
    let undone = stopped(|mut player| {
        player.cancel();
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(player.poll(), None, "la réponse n'a plus cours");
    });
    assert!(undone < limit, "{undone:?}");
    let replaced = stopped(|mut player| {
        player.request(&some_view(), &[end_turn()]);
        while player.poll().is_none() {
            std::thread::yield_now();
        }
    });
    assert!(replaced < limit, "{replaced:?}");
}

/// Reconnaît une sorte de décision à l'une de ses actions légales.
type ActionKind = fn(&Action) -> bool;

/// Les décisions prises par le joueur `player` dans la partie jouée.
fn decided_by(runner: &GameRunner, player: PlayerId) -> Vec<&[Action]> {
    runner
        .decision_log()
        .entries()
        .iter()
        .filter(|record| record.player == player)
        .map(|record| record.legal_actions.as_slice())
        .collect()
}

// Spec #200, C10 : l'ordinateur répond seul aux décisions qui lui viennent hors de son tour :
// sa tactique, sa défense quand on l'attaque, sans faire attendre la
// partie (MKUE p. 3 : il suit les mêmes règles qu'un humain). Parties jouées au hasard : l'autre
// siège y tient la place de l'humain.
#[test]
fn ai_answers_off_turn_decisions() {
    const AI: PlayerId = PlayerId(1);
    let kinds: [(&str, ActionKind); 2] = [
        ("tactique", |a| matches!(a, Action::ChooseTactic { .. })),
        ("défense", |a| matches!(a, Action::AttendDuel { .. })),
    ];
    let mut answered = [false; 2];
    for seed in 1..=10 {
        let config = config(seed, ScenarioId::BlitzConquest, 2);
        let mut runner = GameRunner::new(config.clone(), ai_players(&config));
        play_out(&mut runner).expect("l'ordinateur ne fait jamais attendre la partie");
        for legal in decided_by(&runner, AI) {
            for (found, (_, kind)) in answered.iter_mut().zip(&kinds) {
                *found |= legal.iter().any(kind);
            }
        }
    }
    for (found, (name, _)) in answered.iter().zip(&kinds) {
        assert!(found, "l'ordinateur n'a jamais répondu : {name}");
    }
}

// Spec #200, C10 : invité à un assaut coopératif (spec #197, MKUE p. 13, 3.c), l'ordinateur
// répond aussitôt, par une réponse légale. Le joueur aléatoire ne propose jamais d'assaut : état
// posé.
#[test]
fn ai_answers_cooperative_invitation() {
    use cooperatif::{LEA, SAM, act, propose, two};
    let state = act(&two(), propose(&[(LEA, 2), (SAM, 1)]));
    assert_eq!(
        arcanum_core::pending_decision(&state).map(|d| d.player),
        Some(SAM)
    );
    let legal = arcanum_core::legal_actions(&state, SAM);
    let mut ai = ai_player(&ai_seat(5), 0);
    ai.request(&view(&state, SAM), &legal);
    let choice = ai.poll().expect("réponse sans attendre");
    assert!(matches!(
        legal[choice],
        Action::AnswerCooperativeAssault { .. }
    ));
}

// Spec #200, C10 : une récompense de niveau (MKUE p. 11, 6.b), répondue aussitôt. Le joueur
// aléatoire gagne rarement assez de gloire : sa gloire est posée au niveau 2 avant sa fin de tour.
#[test]
fn ai_answers_level_reward() {
    const AI: PlayerId = PlayerId(1);
    let config = config(4, ScenarioId::BlitzConquest, 2);
    let mut rngs = config.rngs();
    let mut state = new_game(&config, &mut rngs)
        .iter()
        .fold(GameState::default(), apply);
    let mut others = RandomPlayer::new(1);
    let mut decide_with = |state: &GameState, player: PlayerId, pick: usize| {
        let legal = arcanum_core::legal_actions(state, player);
        let events = arcanum_core::decide(state, player, &legal[pick], &mut rngs).expect("légale");
        events.iter().fold(state.clone(), apply)
    };
    // Jusqu'au tour de l'ordinateur, une fois sa tactique prise.
    loop {
        let player = arcanum_core::pending_decision(&state)
            .expect("partie en cours")
            .player;
        let legal = arcanum_core::legal_actions(&state, player);
        if player == AI && legal.iter().any(|a| matches!(a, Action::EndTurn { .. })) {
            break;
        }
        others.request(&view(&state, player), &legal);
        let pick = others.poll().expect("réponse");
        state = decide_with(&state, player, pick);
    }
    let state = apply(
        state,
        &arcanum_core::Event::FameGained {
            player: AI,
            fame: 3,
        },
    );
    let legal = arcanum_core::legal_actions(&state, AI);
    let end = legal
        .iter()
        .position(|a| matches!(a, Action::EndTurn { .. }))
        .expect("fin de tour");
    let state = decide_with(&state, AI, end);
    assert_eq!(
        arcanum_core::pending_decision(&state).map(|d| d.player),
        Some(AI)
    );
    let legal = arcanum_core::legal_actions(&state, AI);
    assert!(
        legal.iter().any(|a| matches!(
            a,
            Action::ChooseSkill { .. } | Action::GainAdvancedAction { .. }
        )),
        "une récompense de niveau attend : {legal:?}"
    );
    let mut ai = ai_player(&ai_seat(5), 0);
    ai.request(&view(&state, AI), &legal);
    assert!(ai.poll().is_some_and(|choice| choice < legal.len()));
}
