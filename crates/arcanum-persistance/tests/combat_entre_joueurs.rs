//! Scénario de la spec #194 (étape 8) : une partie sauvegardée en plein combat entre joueurs se
//! recharge à l'identique.

use std::cell::RefCell;
use std::rc::Rc;

use arcanum_core::{Action, GameConfig, GameRunner, Hero, Player, PlayerView, Scenario};
use arcanum_persistance::{SaveGame, load, save};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Joueur au hasard qui attaque l'autre héros dès que c'est permis ; les deux sièges partagent
/// le même générateur.
#[derive(Clone)]
struct Aggressive {
    rng: Rc<RefCell<ChaCha8Rng>>,
    choice: usize,
}

impl Player for Aggressive {
    fn request(&mut self, _view: &PlayerView, legal_actions: &[Action]) {
        self.choice = legal_actions
            .iter()
            .position(|action| matches!(action, Action::AttackPlayer { .. }))
            .unwrap_or_else(|| self.rng.borrow_mut().random_range(0..legal_actions.len()));
    }

    fn poll(&mut self) -> Option<usize> {
        Some(self.choice)
    }
}

fn seats(seed: u64) -> Vec<Box<dyn Player>> {
    let rng = Rc::new(RefCell::new(ChaCha8Rng::seed_from_u64(seed)));
    (0..2)
        .map(|_| {
            Box::new(Aggressive {
                rng: Rc::clone(&rng),
                choice: 0,
            }) as Box<dyn Player>
        })
        .collect()
}

/// Joue au hasard jusqu'à un combat entre joueurs en cours, sur la première graine qui en donne.
fn runner_in_duel() -> GameRunner {
    for seed in 0..50 {
        let config = GameConfig {
            heroes: vec![Hero::Arythea, Hero::Tovak],
            ..GameConfig::solo(seed, Scenario::full_conquest(), Hero::Arythea)
        };
        let mut runner = GameRunner::new(config, seats(seed));
        for _ in 0..400 {
            if runner
                .state()
                .duel()
                .is_some_and(|duel| duel.outcome.is_none())
                && runner
                    .state()
                    .duel()
                    .is_some_and(|duel| duel.history.len() > 1)
            {
                return runner;
            }
            if runner.step().is_err() {
                break;
            }
        }
    }
    panic!("aucune graine ne mène à un combat entre joueurs");
}

// Spec #194, étape 8 — spec 024 (sauvegarde) ; spec #52, C12 (empreinte du format).
#[test]
fn save_during_a_duel_round_trip() {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let original = runner_in_duel();
    let game =
        SaveGame::from_runner(&original, "2026-12-10T10:00:00+01:00").expect("partie commencée");
    let path = save(dir.path(), "partie", &game).expect("sauvegarde écrite");
    let loaded = load(&path).expect("sauvegarde lue");
    assert_eq!(loaded, game);
    let reloaded = loaded.resume(seats(99)).expect("partie reprise");
    assert_eq!(reloaded.state(), original.state());
    assert!(
        reloaded.state().duel().is_some(),
        "combat entre joueurs rechargé"
    );
}
