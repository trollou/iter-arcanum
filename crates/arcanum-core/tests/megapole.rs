//! Scénarios de la spec #502 (Mégapole) : deux cités voisines qui n'en font qu'une.

use std::collections::BTreeSet;

use arcanum_core::{
    Action, BasicAction, BasicColor, CardId, CardPlay, CastTargets, CityHalf, CityRule,
    ConfigError, DeedCard, Enemy, EnemyColor, EnemyToken, Event, GameConfig, GameContent, GameRngs,
    GameState, Hero, Hex, ManaPayment, RngUsage, Scenario, ScenarioError, Spell, TileId, TimeOfDay,
    apply, view,
};

use BasicAction::*;

mod arene;
use arene::*;

// --- Outils ---

/// Les graines essayées pour un tirage.
const SEEDS: std::ops::Range<u64> = 0..20;

/// La case de la tuile à l'est, voisine de la seule moitié droite (clairière ou plaine).
const NEAR_RIGHT: Hex = Hex::new(6, -5);

fn sandbox_megapolis(level: u8) -> Scenario {
    Scenario::sandbox()
        .with_megapolis(level)
        .expect("Mégapole permise au bac à sable")
}

/// Une cité révélée par l'exploration : ses moitiés (case, couleur, niveau) et ses défenseurs.
#[derive(Clone, Debug, Default)]
struct Revealed {
    halves: Vec<(Hex, BasicColor, u8)>,
    defenders: Vec<(EnemyToken, Hex)>,
}

impl Revealed {
    /// Les défenseurs attendus de `cities.ron`, moitié gauche d'abord.
    fn garrison(&self) -> Vec<(EnemyColor, Hex)> {
        self.halves
            .iter()
            .flat_map(|&(hex, color, level)| {
                GameContent::embedded()
                    .city_garrison(color, level)
                    .iter()
                    .map(move |&defender| (defender, hex))
            })
            .collect()
    }

    fn placed(&self) -> Vec<(EnemyColor, Hex)> {
        self.defenders
            .iter()
            .map(|&(token, hex)| (token.color(), hex))
            .collect()
    }

    fn levels(&self) -> Vec<u8> {
        self.halves.iter().map(|&(_, _, level)| level).collect()
    }
}

/// Les cités que révèlent ces événements, dans l'ordre.
fn cities_in(events: &[Event]) -> Vec<Revealed> {
    let mut cities: Vec<Revealed> = Vec::new();
    for event in events {
        match *event {
            Event::CityPlaced { hex, color, level } => cities.push(Revealed {
                halves: vec![(hex, color, level)],
                ..Revealed::default()
            }),
            Event::MegapolisPlaced {
                city,
                hex,
                color,
                level,
            } => {
                let last = cities.last_mut().expect("la moitié gauche d'abord");
                assert_eq!(last.halves[0].0, city);
                last.halves.push((hex, color, level));
            }
            Event::DefenderPlaced { token, hex } => {
                if let Some(city) = cities
                    .last_mut()
                    .filter(|city| city.halves.iter().any(|half| half.0 == hex))
                {
                    city.defenders.push((token, hex));
                }
            }
            _ => {}
        }
    }
    cities
}

/// Explorer depuis le village la tuile `tile` d'une partie à Mégapole de niveau `level`, avec la
/// première graine qui tire `right` pour la moitié droite : les événements et l'état.
fn explored(level: u8, tile: TileId, right: BasicColor) -> (Vec<Event>, GameState) {
    let state = arena_in(sandbox_megapolis(level), &[tile]);
    (0..100)
        .map(|seed| explore_somewhere(&state, &mut GameRngs::new(seed)))
        .find(|events| {
            events.iter().any(
                |event| matches!(event, Event::MegapolisPlaced { color, .. } if *color == right),
            )
        })
        .map(|events| {
            let after = events.iter().fold(state, apply);
            (events, after)
        })
        .unwrap_or_else(|| panic!("aucune graine ne tire une moitié droite {right:?}"))
}

/// Une Mégapole conquise par le joueur seul : `shields` Boucliers, la figurine sur `figure`.
fn conquered(tile: TileId, right: BasicColor, figure: Hex, hand: Vec<CardId>) -> Vec<Event> {
    let mut events = City {
        scenario: sandbox_megapolis(9),
        tile,
        figure,
        hand,
        defenders: Vec::new(),
        right: Some(RightHalf {
            color: right,
            level: 4,
            defenders: Vec::new(),
        }),
        ..City::default()
    }
    .events();
    events.push(Event::CityConquered {
        hex: CITY,
        leader: SOLO,
    });
    events
}

// --- Révélation ---

// C1 — MKUE p. 18, *Megapolis* : la dernière tuile de cité porte deux cités, une seconde carte
// tirée pour la case à l'est ; chacune a ses défenseurs.
#[test]
fn megapolis_is_two_cities_on_one_tile() {
    use EnemyColor::*;
    let (events, state) = explored(9, TileId::Core(6), BasicColor::Green);
    let (center, east) = (CITY, RIGHT_HALF);
    let first = state.city_of(center).expect("la cité").1.clone();
    assert_eq!((first.color, first.level), (BasicColor::Blue, 5));
    assert_eq!(
        first.second,
        Some(CityHalf {
            hex: east,
            color: BasicColor::Green,
            level: 4,
        })
    );
    // Une seule cité, la même depuis les deux cases.
    assert_eq!(state.cities().len(), 1);
    assert_eq!(state.city_of(east), Some((center, &first)));
    assert_eq!(first.total_level(), 9);
    let defenders = [
        (Violet, center),
        (Violet, center),
        (White, center),
        (Grey, east),
        (Brown, east),
        (White, east),
    ];
    let [city] = &cities_in(&events)[..] else {
        panic!("une cité attendue");
    };
    assert_eq!(city.placed(), defenders);
    let seen = view(&state, SOLO);
    assert_eq!(seen.city_of(east), Some((center, &first)));
    assert_eq!(
        seen.face_down_defenders.get(&center),
        Some(&vec![Violet, Violet, White])
    );
    assert_eq!(
        seen.face_down_defenders.get(&east),
        Some(&vec![Grey, Brown, White])
    );
}

// C2 — MKUE p. 18 : le niveau se partage, la moitié arrondie au-dessus à gauche.
#[test]
fn megapolis_level_is_split_left_first() {
    for (level, halves, garrison) in [
        (2, [1, 1], None),
        (9, [5, 4], None),
        (22, [11, 11], Some(10)),
    ] {
        // Rouge à droite : cinq défenseurs au niveau 11, comme la bleue.
        let (events, _) = explored(level, TileId::Core(6), BasicColor::Red);
        let [city] = &cities_in(&events)[..] else {
            panic!("une cité attendue");
        };
        assert_eq!(city.levels(), halves, "niveau {level}");
        assert_eq!(city.placed(), city.garrison(), "niveau {level}");
        if let Some(count) = garrison {
            assert_eq!(city.defenders.len(), count);
        }
    }
}

// C3 — MKUE p. 18 : ce que la tuile imprime à l'est ne compte plus.
#[test]
fn megapolis_covers_the_printed_enemy() {
    let (events, state) = explored(9, TileId::Core(5), BasicColor::Blue);
    let orcs: Vec<Hex> = events
        .iter()
        .filter_map(|event| match event {
            Event::EnemyTokenPlaced { hex, .. } => Some(*hex),
            _ => None,
        })
        .collect();
    // Le côté S-O, comme d'habitude.
    assert_eq!(orcs, [NEAR_CITY]);
    assert!(
        state
            .enemy_tokens_at(RIGHT_HALF)
            .iter()
            .all(|token| token.color() != EnemyColor::Green)
    );
    // Sans Mégapole, les deux orques.
    let plain = arena_in(Scenario::sandbox(), &[TileId::Core(5)]);
    let count = explore_somewhere(&plain, &mut GameRngs::new(0))
        .iter()
        .filter(|event| matches!(event, Event::EnemyTokenPlaced { .. }))
        .count();
    assert_eq!(count, 2);
}

// C4 — MKUE p. 18 : toujours la dernière cité révélée ; sa seconde carte est tirée parmi celles pas
// encore en jeu.
#[test]
fn last_city_becomes_the_megapolis() {
    let solo = Scenario::solo_conquest()
        .without_dummy()
        .with_megapolis(8)
        .expect("Mégapole permise en solitaire");
    for scenario in [solo, solo.with_random_cities()] {
        let mut colors = BTreeSet::new();
        for seed in SEEDS {
            let tiles = [TileId::Core(6), TileId::Core(7)];
            let mut state = more_countryside(arena_in(scenario, &tiles), 4);
            let mut rngs = GameRngs::new(seed);
            let mut cities = Vec::new();
            for _ in 0..2 {
                let events = explore_somewhere(&state, &mut rngs);
                state = events.iter().fold(state, apply);
                cities.extend(cities_in(&events));
            }
            assert_eq!(cities[0].levels(), [5], "graine {seed}");
            assert_eq!(cities[1].levels(), [4, 4], "graine {seed}");
            let in_play: BTreeSet<BasicColor> = cities
                .iter()
                .flat_map(|city| &city.halves)
                .map(|half| half.1)
                .collect();
            assert_eq!(in_play.len(), 3, "graine {seed} : {cities:?}");
            assert_eq!(cities[1].placed(), cities[1].garrison());
            colors.insert(cities[1].halves[1].1);
        }
        assert!(colors.len() > 1, "toujours {colors:?}");
    }
}

// C5 — MKUE p. 18 ; carte City (*even at Night*) : à côté de la moitié droite, c'est être à côté de
// la Mégapole.
#[test]
fn megapolis_next_to_the_explorer_is_revealed() {
    let mut events = Sandbox {
        scenario: sandbox_megapolis(9),
        figure: Some(NEAR_RIGHT),
        hand: vec![card(March, 1)],
        next: vec![TileId::Countryside(3), TileId::Core(6)],
        time: TimeOfDay::Night,
        ..Sandbox::default()
    }
    .events();
    events.push(Event::TileRevealed {
        tile: TileId::Countryside(3),
        position: KEEP_POSITION,
    });
    let state = done(&state_of(&events), basic(card(March, 1)));
    let state = done(
        &state,
        Action::Explore {
            position: CITY_POSITION,
        },
    );
    for hex in [CITY, RIGHT_HALF] {
        assert!(
            !state.enemy_tokens_at(hex).is_empty(),
            "défenseurs sur {hex:?}"
        );
        assert!(!state.is_face_down(hex), "{hex:?} retournée");
    }
}

// C6 — MKUE p. 18 ; p. 7, 3.a : le terrain imprimé (un Lac) ne compte plus, y entrer coûte 2.
#[test]
fn megapolis_right_half_ignores_its_terrain() {
    for time in [TimeOfDay::Day, TimeOfDay::Night] {
        let mut events = conquered(
            TileId::Core(6),
            BasicColor::Green,
            CITY,
            vec![card(March, 1)],
        );
        events.push(Event::RoundStarted {
            round: 1,
            time_of_day: time,
        });
        let state = done(&state_of(&events), basic(card(March, 1)));
        assert_eq!(
            events_of(&state, &Action::MoveHero { to: RIGHT_HALF }),
            [Event::HeroMoved {
                player: SOLO,
                from: CITY,
                to: RIGHT_HALF,
                cost: 2,
            }],
            "{time:?}"
        );
    }
}

// C7 — MKUE p. 18 ; carte *Restoration* : la forêt imprimée sous la moitié droite n'en est plus une.
#[test]
fn megapolis_right_half_is_no_forest() {
    let restoration = CardId::new(DeedCard::Spell(Spell::Restoration), 1);
    let state = state_of(&conquered(
        TileId::Core(7),
        BasicColor::Green,
        RIGHT_HALF,
        vec![restoration, wound(1), wound(2)],
    ));
    let state = done(
        &state,
        Action::PlayCard {
            card: restoration,
            play: CardPlay::Cast {
                option: 0,
                mana: ManaPayment::Die(GREEN_DIE),
                black: None,
                extra_mana: None,
                enemy: None,
                from_offer: false,
                targets: CastTargets::default(),
            },
        },
    );
    assert_eq!(state.healing_points(SOLO), 3);
}

// Spec #502, *Hasard* : la seconde carte prend le générateur des cartes de cité, et lui seul.
#[test]
fn megapolis_draw_only_uses_the_city_cards() {
    let mut rngs = GameRngs::new(5);
    explore_somewhere(
        &arena_in(sandbox_megapolis(9), &[TileId::Core(6)]),
        &mut rngs,
    );
    let used: Vec<RngUsage> = rngs.positions().into_keys().collect();
    assert_eq!(used, [RngUsage::CityCard]);
}

// --- Configuration ---

// L1 — MKUE p. 18 : trois cités au plus, et un niveau de 2 à 22.
#[test]
fn megapolis_configuration_is_checked() {
    let solo = Scenario::solo_conquest();
    for level in [1, 23] {
        assert_eq!(
            solo.with_megapolis(level),
            Err(ScenarioError::InvalidMegapolisLevel { min: 2, max: 22 })
        );
    }
    for level in [2, 22] {
        let megapolis = solo.with_megapolis(level).expect("niveau permis");
        assert_eq!(megapolis.megapolis(), Some(level));
        // Les autres cités gardent leur niveau, la Mégapole n'y est pas.
        assert_eq!(megapolis.city_levels(), [5]);
    }
    for refused in [
        Scenario::first_reconnaissance(),
        solo.with_cities(CityRule::Closed),
        Scenario::full_cooperation().for_players(3),
        Scenario::blitz_conquest().for_players(4),
    ] {
        assert_eq!(
            refused.with_megapolis(9),
            Err(ScenarioError::MegapolisNotAllowed),
            "{:?}",
            refused.id()
        );
    }
    // À la taille de la partie : la conquête totale va jusqu'à trois cités à trois joueurs.
    let conquest = Scenario::full_conquest()
        .with_megapolis(9)
        .expect("deux cités au départ");
    let config = |players: usize| GameConfig {
        heroes: Hero::ALL[..players].to_vec(),
        ..GameConfig::solo(0, conquest, Hero::Arythea)
    };
    assert_eq!(conquest.for_players(3).megapolis(), Some(9));
    assert_eq!(config(3).validate(), Ok(()));
    assert_eq!(
        config(4).validate(),
        Err(ConfigError::Megapolis(ScenarioError::MegapolisNotAllowed))
    );
    assert_eq!(solo.megapolis(), None);
}

// L2 — Spec 033 ; spec #438, L1 : pile et défausse vides, le défenseur vient d'une autre pile.
#[test]
fn megapolis_garrison_borrows_from_other_piles() {
    let state = apply(
        arena_in(sandbox_megapolis(22), &[TileId::Core(6)]),
        &Event::EnemyPileShuffled {
            color: EnemyColor::White,
            order: vec![token(Enemy::Freezers, 1)],
        },
    );
    let events = explore_somewhere(&state, &mut GameRngs::new(0));
    let [city] = &cities_in(&events)[..] else {
        panic!("une cité attendue");
    };
    let white = city
        .placed()
        .iter()
        .filter(|(c, _)| *c == EnemyColor::White)
        .count();
    assert_eq!((city.defenders.len(), white), (10, 1));
}
