//! Scénarios de la spec #438 : niveaux des cités réglables, couleurs au hasard.

use std::collections::BTreeSet;

use arcanum_core::{
    Action, BasicAction, BasicColor, CardPlay, CityLevels, CityRule, Effect, Enemy, EnemyAbility,
    EnemyColor, Event, Feature, GameConfig, GameContent, GameRngs, GameState, Hero, Hex, MoveCost,
    Scenario, SidewaysEffect, Site, Tactic, Terrain, TileId, TimeOfDay, apply, decide,
    legal_actions, move_cost, new_game, pending_decision, view,
};

use BasicAction::*;

mod arene;
use arene::*;

// --- Outils ---

const CITY_TILES: [TileId; 4] = [
    TileId::Core(5),
    TileId::Core(6),
    TileId::Core(7),
    TileId::Core(8),
];

/// Les graines essayées pour un tirage.
const SEEDS: std::ops::Range<u64> = 0..20;

/// Une cité révélée : sa case, sa couleur, son niveau et les piles de ses défenseurs.
#[derive(Clone, Debug, PartialEq)]
struct Revealed {
    hex: Hex,
    color: BasicColor,
    level: u8,
    defenders: Vec<EnemyColor>,
}

/// Le bac à sable de l'arène dans `scenario`, `tiles` sur le dessus de la pioche.
fn arena_in(scenario: Scenario, tiles: &[TileId]) -> GameState {
    Sandbox {
        scenario,
        figure: Some(VILLAGE),
        hand: vec![card(March, 1), card(March, 2)],
        next: tiles.to_vec(),
        ..Sandbox::default()
    }
    .state()
}

/// `count` tuiles de campagne posées autour des autres : de quoi poser ensuite des tuiles royaume, qui
/// touchent deux tuiles et évitent la côte (MKUE p. 7, 5.e ; p. 14).
fn more_countryside(mut state: GameState, count: usize) -> GameState {
    let shape = state.scenario().expect("scénario").shape();
    for _ in 0..count {
        let placed: Vec<TileId> = state.map().tiles().map(|(_, tile)| tile).collect();
        let tile = (1..=11)
            .map(TileId::Countryside)
            .find(|tile| !placed.contains(tile))
            .expect("une tuile de campagne libre");
        let position = state
            .map()
            .free_neighbor_positions()
            .into_iter()
            .find(|&position| shape.allows(position))
            .expect("un emplacement libre");
        state = apply(state, &Event::TileRevealed { tile, position });
    }
    state
}

/// La figurine posée sur une case d'où elle peut explorer, avec le mouvement qu'il faut, puis la
/// tuile du dessus révélée.
fn explore_somewhere(state: &GameState, rngs: &mut GameRngs) -> Vec<Event> {
    let player = pending_decision(state).expect("une décision").player;
    let hexes: Vec<Hex> = state
        .map()
        .tiles()
        .flat_map(|(position, _)| position.hexes())
        .collect();
    for to in hexes {
        let posed = [
            Event::HeroMoved {
                player,
                from: state.figure(player).expect("figurine"),
                to,
                cost: 0,
            },
            Event::CardPlayed {
                player,
                card: state.hand(player)[0],
                play: CardPlay::Sideways(SidewaysEffect::Move),
                effect: Effect::Move(2),
            },
        ];
        let ready = posed.iter().fold(state.clone(), apply);
        let explore = legal_actions(&ready, player)
            .into_iter()
            .find(|action| matches!(action, Action::Explore { .. }));
        if let Some(explore) = explore {
            let mut events = posed.to_vec();
            events.extend(decide(&ready, player, &explore, rngs).expect("exploration légale"));
            return events;
        }
    }
    panic!(
        "aucune case d'où explorer : {:?}",
        state.map().tiles().collect::<Vec<_>>()
    );
}

/// Les `count` prochaines tuiles révélées une à une : l'état, et les cités dans l'ordre.
fn explore_cities(
    mut state: GameState,
    rngs: &mut GameRngs,
    count: usize,
) -> (GameState, Vec<Revealed>) {
    let mut cities = Vec::new();
    for _ in 0..count {
        for event in explore_somewhere(&state, rngs) {
            match event {
                Event::CityPlaced { hex, color, level } => cities.push(Revealed {
                    hex,
                    color,
                    level,
                    defenders: Vec::new(),
                }),
                Event::DefenderPlaced { token, hex } => {
                    // Les autres sites fortifiés de la tuile ont aussi leur défenseur.
                    if let Some(city) = cities.last_mut().filter(|city| city.hex == hex) {
                        city.defenders.push(token.color());
                    }
                }
                _ => {}
            }
            state = apply(state, &event);
        }
    }
    (state, cities)
}

/// `scenario` à `players` joueurs après la vraie mise en place (graine `seed`), les tactiques
/// prises, les quatre tuiles de cité sur la pioche ; et les générateurs de la partie.
fn four_cities_ahead(scenario: Scenario, players: usize, seed: u64) -> (GameState, GameRngs) {
    let config = GameConfig {
        heroes: Hero::ALL[..players].to_vec(),
        ..GameConfig::solo(seed, scenario, Hero::Arythea)
    };
    let mut rngs = config.rngs();
    let mut state = new_game(&config, &mut rngs)
        .iter()
        .fold(GameState::default(), apply);
    loop {
        let player = pending_decision(&state).expect("une décision").player;
        let Some(tactic) = legal_actions(&state, player).into_iter().find(|action| {
            matches!(
                action,
                // Celles qui ne demandent aucun choix ensuite.
                Action::ChooseTactic {
                    tactic: Tactic::EarlyBird
                        | Tactic::Planning
                        | Tactic::GreatStart
                        | Tactic::TheRightMoment
                }
            )
        }) else {
            break;
        };
        let events = decide(&state, player, &tactic, &mut rngs).expect("tactique légale");
        state = events.iter().fold(state, apply);
    }
    let state = more_countryside(state, 4);
    let order = CITY_TILES.to_vec();
    (apply(state, &Event::TileDeckFormed { order }), rngs)
}

fn levels(cities: &[Revealed]) -> Vec<u8> {
    cities.iter().map(|city| city.level).collect()
}

/// Les défenseurs de `cities.ron` pour cette cité.
fn garrison(city: &Revealed) -> &'static [EnemyColor] {
    GameContent::embedded().city_garrison(city.color, city.level)
}

// --- Niveaux ---

// C1 — MKUE p. 18, *City Levels* : le réglage s'ajoute au niveau de chaque cité.
#[test]
fn city_level_adjustment_applies_to_every_city() {
    for (change, expected) in [(2, [7, 10]), (5, [10, 11]), (-6, [1, 2])] {
        let scenario = Scenario::solo_conquest()
            .without_dummy()
            .with_city_level_change(change);
        let tiles = [TileId::Core(6), TileId::Core(7)];
        let state = more_countryside(arena_in(scenario, &tiles), 4);
        let (_, cities) = explore_cities(state, &mut config(0).rngs(), 2);
        assert_eq!(levels(&cities), expected, "réglage {change}");
        for city in &cities {
            assert_eq!(city.defenders, garrison(city), "réglage {change}");
        }
    }
}

// C2 — MKUE p. 19 et 20 : sans réglage, les niveaux du livret, un par cité.
#[test]
fn default_city_levels_are_the_rulebook_ones() {
    let cases: [(Scenario, usize, &[u8]); 11] = [
        (Scenario::sandbox(), 1, &[5]),
        (Scenario::solo_conquest(), 1, &[5, 8]),
        (Scenario::blitz_conquest(), 2, &[3, 3]),
        (Scenario::blitz_conquest(), 3, &[3, 3, 3]),
        (Scenario::blitz_conquest(), 4, &[3, 3, 3, 3]),
        (Scenario::full_conquest(), 2, &[4, 4]),
        (Scenario::full_conquest(), 4, &[4, 4, 4, 4]),
        (Scenario::blitz_cooperation(), 2, &[5, 8]),
        (Scenario::blitz_cooperation(), 3, &[5, 8, 11]),
        (Scenario::full_cooperation(), 2, &[5, 5, 8]),
        (Scenario::full_cooperation(), 3, &[5, 5, 5, 11]),
    ];
    for (scenario, players, expected) in cases {
        let sized = scenario.for_players(players);
        assert_eq!(sized.city_level_change(), 0);
        assert_eq!(sized.city_levels(), expected, "{:?}", scenario.id());
    }
    for players in 1..=4 {
        let closed = Scenario::first_reconnaissance().for_players(players);
        assert!(closed.city_levels().is_empty());
    }
}

// C3 — MKUE p. 20, *Variants* : le réglage survit à la taille de la partie.
#[test]
fn city_level_adjustment_survives_the_player_count() {
    let cooperation = Scenario::full_cooperation().with_city_level_change(1);
    assert_eq!(cooperation.for_players(3).city_levels(), [6, 6, 6, 11]);
    let blitz = Scenario::blitz_conquest().with_city_level_change(2);
    let (_, cities) = {
        let (state, mut rngs) = four_cities_ahead(blitz, 4, 3);
        explore_cities(state, &mut rngs, 4)
    };
    assert_eq!(levels(&cities), [5, 5, 5, 5]);
}

// C4 — MKUE p. 18 : la figurine montre de 1 à 11 ; les réglages utiles s'arrêtent là.
#[test]
fn adjusted_levels_stay_between_1_and_11() {
    let solo = Scenario::solo_conquest();
    let adjusted = |change| solo.with_city_level_change(change).city_levels();
    assert_eq!(adjusted(i8::MAX), [11, 11]);
    assert_eq!(adjusted(i8::MIN), [1, 1]);
    let rule = |levels: &[u8]| CityRule::Levels(CityLevels::new(levels).expect("niveaux valides"));
    assert_eq!(solo.with_city_level_change(4).cities(), rule(&[9, 11]));
    assert_eq!(solo.city_level_changes(), -7..=6);
    assert_eq!(Scenario::blitz_conquest().city_level_changes(), -2..=8);
    // Les bornes partent des niveaux du scénario, pas des niveaux réglés.
    assert_eq!(
        solo.with_city_level_change(3).city_level_changes(),
        solo.city_level_changes()
    );
    let closed = Scenario::first_reconnaissance().with_city_level_change(4);
    assert_eq!(closed.city_level_changes(), 0..=0);
    assert_eq!(closed.cities(), CityRule::Closed);
}

// --- Cités au hasard ---

// C5 — MKUE p. 16, *Random Cities* : la carte de cité est tirée à la révélation, couleur imprimée
// comprise ; les défenseurs sont ceux de la couleur tirée.
#[test]
fn random_city_color_is_drawn_when_revealed() {
    let scenario = Scenario::sandbox().with_random_cities();
    let mut colors = BTreeSet::new();
    for seed in SEEDS {
        let state = arena_in(scenario, &[TileId::Core(6)]);
        let (after, cities) = explore_cities(state, &mut GameRngs::new(seed), 1);
        let [city] = &cities[..] else {
            panic!("une cité attendue : {cities:?}");
        };
        let (position, _) = after
            .map()
            .tiles()
            .find(|(_, tile)| *tile == TileId::Core(6))
            .expect("tuile posée");
        assert_eq!((city.hex, city.level), (position.center(), 5));
        assert_eq!(city.defenders, garrison(city), "graine {seed}");
        colors.insert(city.color);
    }
    assert_eq!(colors, BTreeSet::from(BasicColor::ALL));
}

// C6 — MKUE p. 16 : parmi les cartes de cité pas encore en jeu.
#[test]
fn random_cities_never_repeat_a_color() {
    let scenario = Scenario::full_conquest().with_random_cities();
    let mut orders = BTreeSet::new();
    for seed in SEEDS {
        let (state, mut rngs) = four_cities_ahead(scenario, 4, seed);
        let (_, cities) = explore_cities(state, &mut rngs, 4);
        let order: Vec<BasicColor> = cities.iter().map(|city| city.color).collect();
        let distinct: BTreeSet<BasicColor> = order.iter().copied().collect();
        assert_eq!(distinct.len(), 4, "graine {seed} : {order:?}");
        orders.insert(order);
    }
    assert!(
        orders.len() > 1,
        "l'ordre des couleurs change avec la graine"
    );
}

/// La cité de la tuile royaume 6 (bleue imprimée, sur une plaine), tirée rouge.
fn drawn_red(events: Vec<Event>) -> GameState {
    let events: Vec<Event> = events
        .into_iter()
        .map(|event| match event {
            Event::CityPlaced { hex, level, .. } => Event::CityPlaced {
                hex,
                color: BasicColor::Red,
                level,
            },
            other => other,
        })
        .collect();
    state_of(&events)
}

// C8 — MKUE p. 16 ; p. 10, *City Assaults* 1.c ; p. 8, 4.e : tout suit la couleur tirée.
#[test]
fn random_city_follows_its_drawn_color() {
    let red = Some(Feature::Site(Site::City(BasicColor::Red)));
    let gargoyle = token(Enemy::Gargoyle, 1);
    let state = drawn_red(
        City {
            scenario: Scenario::sandbox().with_random_cities(),
            figure: NEAR_CITY,
            defenders: vec![gargoyle],
            face_up: true,
            ..City::default()
        }
        .events(),
    );
    let seen = view(&state, SOLO);
    assert_eq!(state.map().space(CITY).and_then(|s| s.feature), red);
    assert_eq!(seen.map.space(CITY).and_then(|s| s.feature), red);
    assert_eq!(
        seen.cities.get(&CITY).map(|c| c.color),
        Some(BasicColor::Red)
    );

    let state = done(&state, basic(card(March, 1)));
    let state = done(&state, Action::MoveHero { to: CITY });
    let state = done(&state, Action::StartCombat);
    let foe = state
        .combat(SOLO)
        .and_then(|combat| combat.enemy(gargoyle))
        .expect("la Gargouille au combat");
    assert_eq!(foe.city_abilities(), [EnemyAbility::Brutal]);

    // Conquise : un artefact (12 Influence), pas de sort.
    let mut events = conquered_city(TileId::Core(6), CITY, 3, SOLO, vec![card(Promise, 1)]);
    let artifacts: Vec<_> = arcanum_core::Artifact::ALL.map(artifact).to_vec();
    events.extend(deal(
        arcanum_core::CommonDeck::Artifacts,
        arcanum_core::Offer::Spells,
        &artifacts,
        0,
    ));
    let spell = |spell| arcanum_core::CardId::new(arcanum_core::DeedCard::Spell(spell), 1);
    events.extend(spell_offer(&[spell(arcanum_core::Spell::ALL[0])]));
    let state = with_influence(&done(&drawn_red(events), Action::Interact), 12);
    let legal = legal_actions(&state, SOLO);
    assert!(legal.contains(&Action::BuyArtifact));
    assert!(!legal.iter().any(|a| matches!(a, Action::BuySpell { .. })));
}

// C9 — MKUE p. 7, 3.a, note : la case garde le terrain de la tuile, y entrer coûte 2.
#[test]
fn random_city_keeps_the_tile_terrain() {
    let state = drawn_red(City::default().events());
    let space = state.map().space(CITY).expect("case de la cité");
    assert_eq!(
        space.feature,
        Some(Feature::Site(Site::City(BasicColor::Red)))
    );
    assert_eq!(space.terrain, Terrain::Plains);
    for time in [TimeOfDay::Day, TimeOfDay::Night] {
        assert_eq!(move_cost(space, time), MoveCost::Fortified(2));
    }
}

// C10 — Spec 038 : le tirage a son propre générateur, rien d'autre ne bouge.
#[test]
fn random_cities_do_not_shift_other_draws() {
    let setup = |scenario| {
        let config = GameConfig::solo(5, scenario, Hero::Arythea);
        let mut events = new_game(&config, &mut config.rngs());
        // La configuration, qui porte l'option.
        assert!(matches!(events.remove(0), Event::GameStarted { .. }));
        events
    };
    let solo = Scenario::solo_conquest();
    assert_eq!(setup(solo.with_random_cities()), setup(solo));

    // À la révélation, seul le générateur des cartes de cité (et les piles des défenseurs) avance.
    let positions = |scenario, tile| {
        let mut rngs = GameRngs::new(5);
        explore_cities(arena_in(scenario, &[tile]), &mut rngs, 1);
        rngs.positions().into_keys().collect::<Vec<_>>()
    };
    let sandbox = Scenario::sandbox();
    let random = sandbox.with_random_cities();
    let city = TileId::Core(6);
    assert_eq!(positions(sandbox, city), []);
    assert_eq!(positions(random, city), [arcanum_core::RngUsage::CityCard]);
    // Une tuile sans cité ne tire rien.
    assert_eq!(positions(random, TileId::Countryside(3)), []);
}

// L1 — Spec 033 ; spec 062, L1 : 13 jetons blancs demandés pour 10 ; les derniers viennent d'une
// autre pile, chaque cité a son compte.
#[test]
fn four_level_eleven_cities_all_get_defenders() {
    let scenario = Scenario::full_conquest().with_city_level_change(7);
    let (state, mut rngs) = four_cities_ahead(scenario, 4, 1);
    let (after, cities) = explore_cities(state, &mut rngs, 4);
    assert_eq!(levels(&cities), [11; 4]);
    let asked = |wanted| {
        let all = cities.iter().flat_map(garrison);
        all.filter(|&&color| color == wanted).count()
    };
    assert_eq!(asked(EnemyColor::White), 13);
    for city in &cities {
        assert_eq!(after.enemy_tokens_at(city.hex).len(), garrison(city).len());
    }
}
