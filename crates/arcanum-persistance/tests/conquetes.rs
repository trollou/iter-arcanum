//! Scénario de la spec #193 (C25) : une partie de Conquête éclair à deux se sauvegarde et se
//! recharge à l'identique, Gloire de ligne comprise.

use std::cell::RefCell;
use std::rc::Rc;

use arcanum_core::{
    Action, Event, GameConfig, GameRunner, Hero, Player, PlayerId, PlayerView, Scenario,
};
use arcanum_persistance::{SaveGame, load, save};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Joueur au hasard ; les deux sièges partagent le même générateur.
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
    (0..2)
        .map(|_| {
            Box::new(RandomPlayer {
                rng: Rc::clone(&rng),
                count: 0,
            }) as Box<dyn Player>
        })
        .collect()
}

// C25 — spec 024 (sauvegarde) ; spec #52, C12 (empreinte du format).
#[test]
fn blitz_save_round_trip() {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let config = GameConfig {
        heroes: vec![Hero::Arythea, Hero::Tovak],
        ..GameConfig::solo(5, Scenario::blitz_conquest(), Hero::Arythea)
    };
    let mut original = GameRunner::new(config, seats(5));
    for _ in 0..40 {
        original.step().expect("pas sans erreur");
    }
    // Une Gloire de ligne posée à la fin du journal : la partie au hasard n'en donne pas sûrement.
    let mut log = original.log().clone();
    let decision = log.entries().last().map_or(0, |entry| entry.decision);
    log.push(
        decision,
        Event::LineFameGained {
            player: PlayerId(1),
            fame: 1,
        },
    );
    let posed = GameRunner::resume(log, original.rng_positions(), seats(6)).expect("reprise");
    let game =
        SaveGame::from_runner(&posed, "2026-12-09T22:00:00+01:00").expect("partie commencée");
    let path = save(dir.path(), "partie", &game).expect("sauvegarde écrite");
    let loaded = load(&path).expect("sauvegarde lue");
    assert_eq!(loaded, game);
    let reloaded = loaded.resume(seats(7)).expect("partie reprise");
    assert_eq!(reloaded.state(), posed.state());
    assert_eq!(
        reloaded.state().fame(PlayerId(1)),
        original.state().fame(PlayerId(1)) + 1
    );
    assert!(reloaded.state().fame(PlayerId(0)) >= 1);
}
