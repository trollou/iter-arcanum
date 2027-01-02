//! Scénario de la spec 062 (Cités) côté sauvegarde.

use arcanum_core::{
    Action, BasicAction, BasicColor, CityRule, Event, EventLog, GameRunner, GameState, Hex,
    RngPositions, Scenario, TileId, TilePosition,
};
use arcanum_persistance::{SaveGame, load, save};

// L'arène des tests d'arcanum-core, partagée plutôt que recopiée.
#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;
use arene::*;

/// La partie de ces événements, sauvegardée puis rechargée : son état avant et après.
fn round_trip(events: Vec<Event>, name: &str) -> (GameState, GameState) {
    let mut log = EventLog::default();
    for event in events {
        log.push(0, event);
    }
    let runner = GameRunner::resume(log, RngPositions::new(), Vec::new()).expect("journal valide");
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let game =
        SaveGame::from_runner(&runner, "2026-11-19T20:00:00+01:00").expect("partie commencée");
    let path = save(dir.path(), name, &game).expect("sauvegarde écrite");
    let reloaded = load(&path)
        .expect("sauvegarde lue")
        .resume(Vec::new())
        .expect("partie reprise");
    (runner.state().clone(), reloaded.state().clone())
}

// C36 — Spec 024 : une cité à moitié prise (un Bouclier, deux défenseurs restants) se recharge à
// l'identique ; une sauvegarde d'avant la spec 062 a ses cités fermées.
#[test]
fn city_survives_save_and_load() {
    let mut events = City {
        figure: NEAR_CITY,
        face_up: true,
        ..City::default()
    }
    .events();
    let defeated = blue_defenders()[0];
    events.push(Event::EnemyTokenDiscarded {
        hex: CITY,
        token: defeated,
    });
    events.push(Event::CityShieldPlaced {
        player: SOLO,
        hex: CITY,
        enemy: defeated,
    });
    let (before, after) = round_trip(events, "cite");
    assert_eq!(after, before);
    let city = after.city(CITY).expect("cité rechargée");
    assert_eq!(city.shields, vec![SOLO]);
    assert!(!city.is_conquered());
    assert_eq!(after.cities().len(), 1);

    // Le scénario d'une sauvegarde d'avant : sans le champ `cities`.
    let mut old = serde_json::to_value(Scenario::sandbox()).expect("scénario en JSON");
    old.as_object_mut()
        .expect("objet")
        .remove("cities")
        .expect("champ des cités");
    let old: Scenario = serde_json::from_value(old).expect("ancien scénario lu");
    assert_eq!(old.cities(), CityRule::Closed);
}

/// Sauvegarde puis recharge `runner`, avec un nouveau `Puppet`.
fn reloaded(runner: &GameRunner) -> (GameRunner, Puppet) {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let game =
        SaveGame::from_runner(runner, "2026-12-31T20:00:00+01:00").expect("partie commencée");
    let path = save(dir.path(), "hasard", &game).expect("sauvegarde écrite");
    let puppet = Puppet::default();
    let runner = load(&path)
        .expect("sauvegarde lue")
        .resume(vec![Box::new(puppet.clone())])
        .expect("partie reprise");
    (runner, puppet)
}

// Spec #438, C22 — MKUE p. 16, *Random Cities* : la partie rechargée, avant ou après la révélation d'une
// cité aléatoire, a le même état et tire la même cité ensuite.
#[test]
fn random_cities_save_round_trip() {
    let scenario = Scenario::sandbox()
        .with_random_cities()
        .with_city_level_change(2);
    let march = |copy| card(BasicAction::March, copy);
    let (mut original, puppet) = runner(
        Sandbox {
            scenario,
            // Voisine des emplacements A + B et 2B.
            figure: Some(Hex::new(2, -4)),
            hand: vec![march(1), march(2)],
            next: vec![TileId::Core(6), TileId::Core(5)],
            ..Sandbox::default()
        }
        .events(),
    );
    play(&mut original, &puppet, basic(march(1)));
    play(&mut original, &puppet, basic(march(2)));
    for (revealed, position) in [CITY_POSITION, TilePosition::from_lattice(0, 2)]
        .into_iter()
        .enumerate()
    {
        let (mut copy, copy_puppet) = reloaded(&original);
        assert_eq!(
            copy.state(),
            original.state(),
            "{revealed} cité(s) révélée(s)"
        );
        assert_eq!(copy.state().scenario(), Some(&scenario));
        play(&mut copy, &copy_puppet, Action::Explore { position });
        play(&mut original, &puppet, Action::Explore { position });
        assert_eq!(copy.state(), original.state());
        assert_eq!(copy.rng_positions(), original.rng_positions());
    }
    let cities = original.state().cities();
    let mut colors: Vec<_> = cities.values().map(|city| city.color).collect();
    colors.dedup();
    assert_eq!((cities.len(), colors.len()), (2, 2));
    assert!(cities.values().all(|city| city.level == 7));

    // Une sauvegarde d'avant : ni réglage, ni cités aléatoires.
    let mut old = serde_json::to_value(scenario).expect("scénario en JSON");
    let fields = old.as_object_mut().expect("objet");
    fields.remove("city_level_change").expect("réglage");
    fields.remove("random_cities").expect("option");
    let old: Scenario = serde_json::from_value(old).expect("ancien scénario lu");
    assert_eq!(old, Scenario::sandbox());
}

// Spec #502, C36 — MKUE p. 18, *Megapolis* : la partie rechargée avant la révélation tire la même moitié
// droite ; entre deux assauts, puis conquise, elle a le même état.
#[test]
fn megapolis_save_round_trip() {
    let scenario = Scenario::sandbox().with_megapolis(9).expect("une cité");
    let march = card(BasicAction::March, 1);
    let (mut original, puppet) = runner(
        Sandbox {
            scenario,
            figure: Some(VILLAGE),
            hand: vec![march],
            next: vec![TileId::Core(6)],
            ..Sandbox::default()
        }
        .events(),
    );
    play(&mut original, &puppet, basic(march));
    let (mut copy, copy_puppet) = reloaded(&original);
    let explore = Action::Explore {
        position: CITY_POSITION,
    };
    play(&mut copy, &copy_puppet, explore.clone());
    play(&mut original, &puppet, explore);
    assert_eq!(copy.state(), original.state());
    assert_eq!(copy.rng_positions(), original.rng_positions());
    assert_eq!(copy.state().scenario(), Some(&scenario));
    let city = original.state().city(RIGHT_HALF).expect("la Mégapole");
    assert_eq!(city.total_level(), 9);
    let (copy, _) = reloaded(&original);
    assert_eq!(copy.state(), original.state());

    // Entre deux assauts : un Bouclier, les autres défenseurs sur les deux cases.
    let mut events = City {
        scenario,
        figure: NEAR_CITY,
        face_up: true,
        right: Some(RightHalf {
            color: BasicColor::Green,
            level: 4,
            defenders: vec![guardsmen()],
        }),
        ..City::default()
    }
    .events();
    let beaten = blue_defenders()[0];
    events.push(Event::EnemyTokenDiscarded {
        hex: CITY,
        token: beaten,
    });
    events.push(Event::CityShieldPlaced {
        player: SOLO,
        hex: CITY,
        enemy: beaten,
    });
    let (before, after) = round_trip(events.clone(), "megapole-assaut");
    assert_eq!(after, before);
    assert_eq!(after.enemy_tokens_at(RIGHT_HALF), [guardsmen()]);
    let city = after.city(RIGHT_HALF).expect("la Mégapole");
    assert_eq!((city.shields.len(), city.is_conquered()), (1, false));

    events.push(Event::CityConquered {
        hex: CITY,
        leader: SOLO,
    });
    let (before, after) = round_trip(events, "megapole-conquise");
    assert_eq!(after, before);
    let city = after.city(RIGHT_HALF).expect("la Mégapole");
    assert_eq!(city.leader, Some(SOLO));

    // Une sauvegarde d'avant : sans le champ.
    let old = serde_json::to_value(Scenario::sandbox()).expect("scénario en JSON");
    assert!(old.get("megapolis").is_none());
}
