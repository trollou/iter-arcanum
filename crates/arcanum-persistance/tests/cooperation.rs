//! Scénario de la spec #198 (C31) : une partie de Coopération éclair à trois se sauvegarde et se
//! recharge à l'identique, fantôme, tactiques retirées et retrait en attente compris.

use std::cell::RefCell;
use std::rc::Rc;

use arcanum_core::{Action, Event, GameConfig, GameRunner, Hero, Player, PlayerView, Scenario};
use arcanum_persistance::{SaveGame, load, save};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Joueur au hasard ; les sièges partagent le même générateur.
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

// C31 — spec 024 (sauvegarde) ; spec #52, C12 (empreinte du format).
#[test]
fn cooperation_save_round_trip() {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let config = GameConfig {
        heroes: vec![Hero::Arythea, Hero::Tovak, Hero::Goldyx],
        ..GameConfig::solo(5, Scenario::blitz_cooperation(), Hero::Arythea)
    };
    let mut original = GameRunner::new(config, seats(5));
    for _ in 0..40 {
        original.step().expect("pas sans erreur");
    }
    // Une tactique retirée par l'équipe puis la fin de la manche posées à la fin du journal : le
    // retrait en attente suit (la partie au hasard n'y arrive pas sûrement).
    let mut log = original.log().clone();
    let decision = log.entries().last().map_or(0, |entry| entry.decision);
    let tactic = original
        .state()
        .tactic(arcanum_core::PlayerId(0))
        .map(|t| t.tactic);
    log.push(
        decision,
        Event::TacticRemovedByTeam {
            tactic: arcanum_core::Tactic::SparingPower,
        },
    );
    log.push(decision, Event::RoundEnded { round: 1 });
    let posed = GameRunner::resume(log, original.rng_positions(), seats(6)).expect("reprise");
    assert!(posed.state().dummy().is_some());
    assert!(
        posed
            .state()
            .removed_tactics()
            .contains(&arcanum_core::Tactic::SparingPower)
    );
    let tactic = tactic.expect("une tactique en cours");
    assert!(
        posed.state().team_removal().contains(&tactic),
        "retrait en attente"
    );
    let game =
        SaveGame::from_runner(&posed, "2026-12-12T00:00:00+01:00").expect("partie commencée");
    let path = save(dir.path(), "partie", &game).expect("sauvegarde écrite");
    let loaded = load(&path).expect("sauvegarde lue");
    assert_eq!(loaded, game);
    let reloaded = loaded.resume(seats(7)).expect("partie reprise");
    assert_eq!(reloaded.state(), posed.state());
}
