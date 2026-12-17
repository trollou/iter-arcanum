//! Spec #200 : le joueur aléatoire, le joueur d'un siège automatique et le fil de réflexion
//! (C4, C5, C7, C8, C10).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use arcanum_core::{
    Action, AiLevel, AiSeat, GameConfig, GameRunner, GameState, Hero, Player, PlayerCount,
    PlayerId, PlayerView, Scenario, ScenarioId, Seat, StepOutcome, apply, new_game, view,
};
use arcanum_players::{RandomPlayer, Threaded, ai_player};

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
    assert!(seen[2] && seen[3], "le tirage est uniforme entre les autres");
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

/// Les nombres de joueurs permis par un scénario.
fn player_counts(scenario: ScenarioId) -> Vec<usize> {
    match Scenario::of(scenario).players() {
        PlayerCount::Solo => vec![1],
        PlayerCount::Several => vec![2, 3, 4],
        PlayerCount::SoloOrSeveral => vec![1, 2, 3, 4],
        PlayerCount::Cooperative => vec![2, 3],
    }
}

fn play_every_scenario(seeds: impl Iterator<Item = u64> + Clone) {
    for scenario in ScenarioId::ALL {
        for players in player_counts(scenario) {
            for seed in seeds.clone() {
                let config = config(seed, scenario, players);
                let mut runner = GameRunner::new(config.clone(), ai_players(&config));
                if let Err(error) = play_out(&mut runner) {
                    panic!("{scenario:?} à {players}, graine {seed} : {error}");
                }
            }
        }
    }
}

// Spec #200, C8 : des sièges tous aléatoires finissent chaque scénario à chaque nombre de joueurs.
#[test]
fn random_players_finish_every_scenario() {
    play_every_scenario(1..=3);
}

// Spec #200, C8 : le balayage de l'essai de faisabilité, sur 20 graines (`--ignored`).
#[test]
#[ignore]
fn balayer_les_graines() {
    play_every_scenario(1..=20);
}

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
// sa tactique, une invitation à un assaut coopératif, sa défense quand on l'attaque, une
// récompense de niveau (MKUE p. 3 : il suit les mêmes règles qu'un humain).
#[test]
fn ai_answers_off_turn_decisions() {
    const AI: PlayerId = PlayerId(1);
    let kinds: [(&str, fn(&Action) -> bool); 4] = [
        ("tactique", |a| matches!(a, Action::ChooseTactic { .. })),
        ("invitation", |a| {
            matches!(a, Action::AnswerCooperativeAssault { .. })
        }),
        ("défense", |a| matches!(a, Action::AttendDuel { .. })),
        ("récompense de niveau", |a| {
            matches!(a, Action::ChooseSkill { .. })
        }),
    ];
    let mut answered = [false; 4];
    for scenario in [ScenarioId::BlitzConquest, ScenarioId::FullCooperation] {
        for seed in 1..=10 {
            let config = config(seed, scenario, 2);
            let mut runner = GameRunner::new(config.clone(), ai_players(&config));
            play_out(&mut runner).expect("l'ordinateur ne fait jamais attendre la partie");
            for legal in decided_by(&runner, AI) {
                for (found, (_, kind)) in answered.iter_mut().zip(&kinds) {
                    *found |= legal.iter().any(kind);
                }
            }
        }
    }
    for (found, (name, _)) in answered.iter().zip(&kinds) {
        assert!(found, "l'ordinateur n'a jamais répondu : {name}");
    }
}
