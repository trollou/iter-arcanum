//! Scénario de la spec #191 (C29) : une partie à trois se sauvegarde et se recharge à l'identique.

use std::cell::RefCell;
use std::rc::Rc;

use arcanum_core::{
    Action, Event, GameConfig, GameRunner, Hero, Player, PlayerId, PlayerView, Scenario,
    StepOutcome,
};
use arcanum_persistance::{SaveGame, load, save};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

fn config() -> GameConfig {
    GameConfig {
        heroes: vec![Hero::Arythea, Hero::Tovak, Hero::Goldyx],
        ..GameConfig::solo(11, Scenario::first_reconnaissance(), Hero::Arythea)
    }
}

/// Joueur au hasard ; les trois sièges partagent le même générateur.
#[derive(Clone)]
struct RandomPlayer {
    rng: Rc<RefCell<ChaCha8Rng>>,
    count: usize,
}

impl Player for RandomPlayer {
    fn request(&mut self, _view: &PlayerView, legal_actions: &[Action]) {
        self.count = legal_actions.len();
    }

    fn poll(&mut self) -> Option<usize> {
        Some(self.rng.borrow_mut().random_range(0..self.count))
    }
}

fn seats(seed: u64) -> Vec<Box<dyn Player>> {
    let rng = Rc::new(RefCell::new(ChaCha8Rng::seed_from_u64(seed)));
    (0..3)
        .map(|_| {
            Box::new(RandomPlayer {
                rng: Rc::clone(&rng),
                count: 0,
            }) as Box<dyn Player>
        })
        .collect()
}

fn advance(runner: &mut GameRunner, decisions: usize) {
    for _ in 0..decisions {
        if runner.step().expect("pas sans erreur") == StepOutcome::Finished {
            return;
        }
    }
}

// C29 — spec 024 (sauvegarde) appliquée à trois joueurs.
#[test]
fn three_player_game_reloads_identically() {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut original = GameRunner::new(config(), seats(3));
    advance(&mut original, 150);
    // Précondition : les trois joueurs ont joué.
    let mut played: Vec<PlayerId> = original
        .log()
        .entries()
        .iter()
        .filter_map(|entry| match entry.event {
            Event::TurnStarted { player, .. } => Some(player),
            _ => None,
        })
        .collect();
    played.sort();
    played.dedup();
    assert_eq!(played.len(), 3, "les trois joueurs ont joué");
    let game =
        SaveGame::from_runner(&original, "2026-12-08T22:00:00+01:00").expect("partie commencée");
    let path = save(dir.path(), "partie", &game).expect("sauvegarde écrite");

    let loaded = load(&path).expect("sauvegarde lue");
    assert_eq!(loaded, game);
    let mut reloaded = loaded.resume(seats(4)).expect("partie reprise");
    assert_eq!(reloaded.state(), original.state());
    assert_eq!(reloaded.state().turn_order().len(), 3);

    // La suite tire le même hasard : mêmes joueurs au hasard, même partie.
    let mut straight =
        GameRunner::resume(original.log().clone(), original.rng_positions(), seats(4))
            .expect("partie reprise");
    advance(&mut straight, 150);
    advance(&mut reloaded, 150);
    assert_eq!(reloaded.log(), straight.log());
    assert_eq!(reloaded.state(), straight.state());
}

// Spec #192, C4 : le résumé porte les trois héros dans l'ordre du choix ; les noms reviennent
// avec la partie rechargée.
#[test]
fn summary_lists_all_heroes() {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let config = GameConfig {
        player_names: vec!["Léa".to_string(), "Sam".to_string(), "Max".to_string()],
        seats: Vec::new(),
        ..config()
    };
    let mut original = GameRunner::new(config, seats(3));
    advance(&mut original, 20);
    let game =
        SaveGame::from_runner(&original, "2026-12-08T22:00:00+01:00").expect("partie commencée");
    assert_eq!(
        game.summary.heroes,
        [Hero::Arythea, Hero::Tovak, Hero::Goldyx]
    );
    let path = save(dir.path(), "partie", &game).expect("sauvegarde écrite");
    let reloaded = load(&path)
        .expect("sauvegarde lue")
        .resume(seats(4))
        .expect("partie reprise");
    assert_eq!(reloaded.state().player_names(), ["Léa", "Sam", "Max"]);
}
