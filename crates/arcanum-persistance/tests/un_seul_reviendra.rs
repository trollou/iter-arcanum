//! Scénario de la spec #439 (C25) : une partie d'Un seul reviendra se sauvegarde et se recharge après une
//! élimination, et la suite est la même.

use std::cell::RefCell;
use std::rc::Rc;

use arcanum_core::{
    Action, Event, GameConfig, GameRunner, Hero, Player, PlayerId, PlayerView, Scenario,
};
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

// C25 — spec 024 (sauvegarde) ; spec #52, C12 (empreinte du format).
#[test]
fn elimination_save_round_trip() {
    let config = GameConfig {
        heroes: vec![Hero::Arythea, Hero::Tovak, Hero::Goldyx],
        ..GameConfig::solo(
            5,
            Scenario::one_to_return().with_epic_version(),
            Hero::Arythea,
        )
    };
    // Sam, sur le portail à la fin de la manche 1, posé à la fin du journal : au hasard, rien ne dit
    // qu'un héros y finisse.
    let original = GameRunner::new(config, seats(5));
    let mut log = original.log().clone();
    let decision = log.entries().last().map_or(0, |entry| entry.decision);
    log.push(decision, Event::RoundEnded { round: 1 });
    let sam = PlayerId(1);
    log.push(decision, Event::HeroEliminated { player: sam });
    log.push(
        decision,
        Event::RoundStarted {
            round: 2,
            time_of_day: arcanum_core::TimeOfDay::Night,
        },
    );
    let mut posed = GameRunner::resume(log, original.rng_positions(), seats(6)).expect("reprise");
    for _ in 0..10 {
        posed.step().expect("pas sans erreur");
    }
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let game =
        SaveGame::from_runner(&posed, "2027-01-01T22:00:00+01:00").expect("partie commencée");
    let path = save(dir.path(), "partie", &game).expect("sauvegarde écrite");
    let loaded = load(&path).expect("sauvegarde lue");
    assert_eq!(loaded, game);
    // La même suite des deux côtés, au même hasard.
    let resume = |game: &SaveGame| game.clone().resume(seats(7)).expect("partie reprise");
    let (mut reloaded, mut kept) = (resume(&loaded), resume(&game));
    assert_eq!(reloaded.state(), posed.state());
    assert!(reloaded.state().is_eliminated(sam));
    assert_eq!(reloaded.state().figure(sam), None);
    for _ in 0..60 {
        reloaded.step().expect("pas sans erreur");
        kept.step().expect("pas sans erreur");
    }
    assert_eq!(reloaded.state(), kept.state());
    assert!(!reloaded.state().turn_order().contains(&sam));
}
