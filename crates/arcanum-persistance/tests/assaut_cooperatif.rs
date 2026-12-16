//! Spec #197 (C30) : une partie de Coopération totale sauvegardée au milieu d'un assaut
//! coopératif (proposition en attente, puis assauts commencés) se recharge à l'identique.

use std::cell::RefCell;
use std::rc::Rc;

use arcanum_core::{
    Action, BasicColor, EnemyColor, Event, GameConfig, GameRunner, Hero, Hex, Player, PlayerId,
    PlayerView, Scenario, TileId, TilePosition,
};
use arcanum_persistance::{SaveGame, load, save};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Joueur au hasard ; les sièges partagent le même générateur.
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

const CITY: Hex = Hex::new(4, -5);
const LEA: PlayerId = PlayerId(0);
const SAM: PlayerId = PlayerId(1);

fn round_trip(runner: &GameRunner) {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let game =
        SaveGame::from_runner(runner, "2026-12-12T00:00:00+01:00").expect("partie commencée");
    let path = save(dir.path(), "partie", &game).expect("sauvegarde écrite");
    let loaded = load(&path).expect("sauvegarde lue");
    assert_eq!(loaded, game);
    let reloaded = loaded.resume(seats(7)).expect("partie reprise");
    assert_eq!(reloaded.state(), runner.state());
}

// C30 — spec 024 (sauvegarde) ; spec #52, C12 (empreinte du format).
#[test]
fn cooperative_assault_save_round_trip() {
    assault_round_trip(Scenario::full_cooperation());
}

// C11 de la spec #274 : le même parcours en Conquête éclair avec l'option, qui se recharge avec.
#[test]
fn competitive_cooperative_assault_save() {
    let scenario = Scenario::blitz_conquest().with_cooperative_assault();
    assault_round_trip(scenario);
    let config = GameConfig {
        heroes: vec![Hero::Arythea, Hero::Tovak],
        ..GameConfig::solo(5, scenario, Hero::Arythea)
    };
    let runner = GameRunner::new(config, seats(5));
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let game = SaveGame::from_runner(&runner, "2026-12-15T00:00:00+01:00").expect("partie");
    let path = save(dir.path(), "partie", &game).expect("sauvegarde écrite");
    let loaded = load(&path).expect("sauvegarde lue");
    let reloaded = loaded.resume(seats(7)).expect("partie reprise");
    let scenario = reloaded.state().scenario().expect("scénario");
    assert!(scenario.cooperative_assault_allowed());
}

fn assault_round_trip(scenario: Scenario) {
    let config = GameConfig {
        heroes: vec![Hero::Arythea, Hero::Tovak],
        ..GameConfig::solo(5, scenario, Hero::Arythea)
    };
    let mut original = GameRunner::new(config, seats(5));
    for _ in 0..10 {
        original.step().expect("pas sans erreur");
    }
    // La cité, ses défenseurs et la proposition posés à la fin du journal (la partie au hasard
    // n'y arrive pas sûrement).
    let mut log = original.log().clone();
    let decision = log.entries().last().map_or(0, |entry| entry.decision);
    let state = original.state();
    let defenders = [
        state.enemy_pile(EnemyColor::Violet)[0],
        state.enemy_pile(EnemyColor::Violet)[1],
        state.enemy_pile(EnemyColor::White)[0],
    ];
    let mut posed = vec![
        Event::TileRevealed {
            tile: TileId::Core(6),
            position: TilePosition::from_lattice(1, 1),
        },
        Event::CityPlaced {
            hex: CITY,
            color: BasicColor::Blue,
            level: 5,
        },
    ];
    posed.extend(
        defenders
            .iter()
            .map(|&token| Event::DefenderPlaced { token, hex: CITY }),
    );
    posed.extend(
        defenders
            .iter()
            .map(|&token| Event::EnemyTokenRevealed { hex: CITY, token }),
    );
    posed.push(Event::CooperativeAssaultProposed {
        initiator: LEA,
        city: CITY,
        shares: vec![(LEA, 2), (SAM, 1)],
    });
    for event in posed {
        log.push(decision, event);
    }
    let proposed =
        GameRunner::resume(log.clone(), original.rng_positions(), seats(6)).expect("reprise");
    assert!(proposed.state().cooperative_assault().is_some());
    round_trip(&proposed);
    for event in [
        Event::CooperativeAssaultAnswered {
            player: SAM,
            accept: true,
        },
        Event::RoundOrderTokenFlipped { player: SAM },
        Event::CooperativeAssaultStarted {
            shares: vec![
                (LEA, defenders[..2].to_vec()),
                (SAM, defenders[2..].to_vec()),
            ],
        },
        Event::CooperativeAssaultTurn { player: SAM },
    ] {
        log.push(decision, event);
    }
    let started = GameRunner::resume(log, original.rng_positions(), seats(6)).expect("reprise");
    assert_eq!(
        started
            .state()
            .cooperative_assault()
            .map(|assault| assault.enemies_of(SAM).to_vec()),
        Some(defenders[2..].to_vec())
    );
    round_trip(&started);
}
