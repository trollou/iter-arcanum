//! Scénarios de la spec #502 (Mégapole) : deux cités voisines qui n'en font qu'une.

use std::collections::BTreeSet;

use arcanum_core::{
    Action, AdvancedAction, Artifact, BasicAction, BasicColor, CardId, CardPlay, CastTargets,
    CityHalf, CityRule, CombatEnemy, CombatPhase, CommonCard, CommonDeck, ConfigError,
    CooperativeAssaultOffer, DeedCard, Enemy, EnemyAbility, EnemyColor, EnemyToken, Event,
    GameConfig, GameContent, GameRngs, GameState, Hero, Hex, ManaColor, ManaPayment, Offer,
    PlayerId, RngUsage, Scenario, ScenarioError, Spell, Tactic, TileId, TimeOfDay, Unit, UnitCard,
    apply, final_score, is_safe_space, legal_actions, recruit_places, view,
};

use BasicAction::*;

mod arene;
mod cooperatif;

use arene::*;
use cooperatif::{LEA, SAM};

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
        east: Some(TileId::Countryside(3)),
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

// --- Assaut ---

/// Voisine des deux moitiés (plaine ou colline N-E de la tuile de cité).
const NEAR_BOTH: Hex = Hex::new(5, -6);

/// Plaine O de la tuile posée en 2A, voisine de la seule moitié droite.
const BELOW_RIGHT: Hex = Hex::new(5, -4);

/// Le village S-O de la tuile posée en 2A, à un pas de `BELOW_RIGHT`.
const EAST_VILLAGE: Hex = Hex::new(5, -3);

/// Les défenseurs de la moitié droite verte, de niveau 4.
fn green_defenders() -> Vec<EnemyToken> {
    vec![
        guardsmen(),
        token(Enemy::Minotaur, 1),
        token(Enemy::Gunners, 1),
    ]
}

/// Une Mégapole bleue et verte (5 + 4), défenseurs visibles, la figurine voisine des deux moitiés.
fn standing(figure: Hex) -> City {
    City {
        scenario: sandbox_megapolis(9),
        figure,
        face_up: true,
        right: Some(RightHalf {
            color: BasicColor::Green,
            level: 4,
            defenders: green_defenders(),
        }),
        east: Some(TileId::Countryside(3)),
        ..City::default()
    }
}

fn both_garrisons() -> Vec<EnemyToken> {
    [blue_defenders(), green_defenders()].concat()
}

/// Deux Marche jouées : 4 points de mouvement.
fn marching(decor: &City) -> GameState {
    let state = done(&decor.state(), basic(card(March, 1)));
    done(&state, basic(card(March, 2)))
}

fn move_to(hex: Hex) -> Action {
    Action::MoveHero { to: hex }
}

/// L'assaut par le pas vers `half`, le combat engagé.
fn assaulting(decor: &City, half: Hex) -> GameState {
    done(&done(&marching(decor), move_to(half)), Action::StartCombat)
}

fn fought(state: &GameState) -> Vec<EnemyToken> {
    let combat = state.combat(SOLO).expect("combat de l'assaut");
    combat.enemies.iter().map(|enemy| enemy.token).collect()
}

fn enemy(state: &GameState, token: EnemyToken) -> CombatEnemy {
    state
        .combat(SOLO)
        .and_then(|combat| combat.enemy(token))
        .cloned()
        .unwrap_or_else(|| panic!("{token:?} hors du combat"))
}

/// Dans la phase d'attaque, ces ennemis vaincus dans l'ordre.
fn defeating(state: &GameState, defeated: &[EnemyToken]) -> GameState {
    defeated
        .iter()
        .fold(skip_to_attack_phase(state), |state, &token| {
            apply(
                state,
                &Event::EnemiesDefeated {
                    player: SOLO,
                    enemies: vec![token],
                    fame: 0,
                },
            )
        })
}

fn shield(enemy: EnemyToken) -> Event {
    Event::CityShieldPlaced {
        player: SOLO,
        hex: CITY,
        enemy,
    }
}

fn revealed_tokens(events: &[Event]) -> Vec<EnemyToken> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::EnemyTokenRevealed { token, .. } => Some(*token),
            _ => None,
        })
        .collect()
}

// C8 — MKUE p. 18 ; carte City (*even at Night*) : à côté de l'une, tous les défenseurs.
#[test]
fn stepping_next_to_either_half_reveals_all() {
    for time in [TimeOfDay::Day, TimeOfDay::Night] {
        for (from, to) in [(EAST_VILLAGE, BELOW_RIGHT), (VILLAGE, NEAR_CITY)] {
            let decor = City {
                face_up: false,
                time,
                ..standing(from)
            };
            let events = events_of(&marching(&decor), &move_to(to));
            assert_eq!(
                revealed_tokens(&events),
                both_garrisons(),
                "{to:?} {time:?}"
            );
        }
    }
}

// C8 — Spec 043 ; Compendium, *Movement* S13 : le trajet vers une moitié s'arrête au pas qui retourne
// les défenseurs, même s'ils sont tous sur l'autre.
#[test]
fn route_to_a_half_stops_when_any_defender_is_revealed() {
    let mut decor = City {
        face_up: false,
        ..standing(EAST_VILLAGE)
    };
    if let Some(right) = &mut decor.right {
        right.defenders.clear();
    }
    let events = events_of(&marching(&decor), &Action::FollowRoute { to: RIGHT_HALF });
    assert_eq!(revealed_tokens(&events), blue_defenders());
    let stop = events.iter().rev().find_map(|event| match event {
        Event::HeroMoved { to, .. } => Some(*to),
        _ => None,
    });
    assert_eq!(stop, Some(BELOW_RIGHT));
}

// C9 — MKUE p. 18 ; p. 10 : un seul assaut, contre les défenseurs des deux moitiés, fortifiés, et
// l'ennemi errant que ce pas provoque.
#[test]
fn megapolis_assault_faces_both_garrisons() {
    let decor = City {
        placed: vec![(prowlers(), BELOW_RIGHT)],
        ..standing(NEAR_RIGHT)
    };
    let state = marching(&decor);
    let events = events_of(&state, &move_to(RIGHT_HALF));
    assert_eq!(
        events,
        [
            Event::HeroMoved {
                player: SOLO,
                from: NEAR_RIGHT,
                to: RIGHT_HALF,
                cost: 2,
            },
            Event::AssaultStarted {
                player: SOLO,
                site: RIGHT_HALF,
                from: NEAR_RIGHT,
            },
            Event::ReputationChanged {
                player: SOLO,
                change: -1,
            },
            Event::EnemiesProvoked {
                player: SOLO,
                enemies: vec![BELOW_RIGHT],
            },
        ]
    );
    let state = done(&events.iter().fold(state, apply), Action::StartCombat);
    let combat = state.combat(SOLO).expect("combat de l'assaut");
    let fortified: Vec<EnemyToken> = combat
        .enemies
        .iter()
        .filter(|enemy| enemy.site_fortified)
        .map(|enemy| enemy.token)
        .collect();
    assert_eq!(fortified, both_garrisons());
    assert_eq!(fought(&state).len(), 7);
    assert_eq!(enemy(&state, prowlers()).city, None);
}

// C10 — MKUE p. 18 : entre les deux, la moitié au choix, la même garnison ; un trajet n'en traverse
// aucune.
#[test]
fn either_half_can_be_entered() {
    let decor = standing(NEAR_BOTH);
    for half in [CITY, RIGHT_HALF] {
        let state = assaulting(&decor, half);
        assert_eq!(fought(&state), both_garrisons(), "{half:?}");
        assert_eq!(state.figure(SOLO), Some(half));
    }
    let routes = |figure| {
        legal_actions(&marching(&standing(figure)), SOLO)
            .into_iter()
            .filter_map(|action| match action {
                Action::FollowRoute { to } => Some(to),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert!(!routes(NEAR_RIGHT).contains(&CITY));
    // Le trajet jusqu'à la moitié droite est un assaut.
    assert!(routes(EAST_VILLAGE).contains(&RIGHT_HALF));
    let events = events_of(
        &marching(&standing(EAST_VILLAGE)),
        &Action::FollowRoute { to: RIGHT_HALF },
    );
    assert!(events.contains(&Event::AssaultStarted {
        player: SOLO,
        site: RIGHT_HALF,
        from: BELOW_RIGHT,
    }));
}

/// L'assaut par la gauche d'une Mégapole de ces couleurs et de ces défenseurs.
fn colored_assault(
    tile: TileId,
    left: Vec<EnemyToken>,
    color: BasicColor,
    right: Vec<EnemyToken>,
) -> GameState {
    let decor = City {
        tile,
        defenders: left,
        right: Some(RightHalf {
            color,
            level: 4,
            defenders: right,
        }),
        ..standing(NEAR_BOTH)
    };
    assaulting(&decor, CITY)
}

// C11 — MKUE p. 18 ; p. 10, *City Assaults* 1 : chaque défenseur a les bonus des deux couleurs.
#[test]
fn megapolis_defenders_have_both_bonuses() {
    let (ice, altem) = (token(Enemy::IceMages, 1), token(Enemy::AltemMages, 1));
    let state = colored_assault(TileId::Core(6), vec![ice], BasicColor::White, vec![altem]);
    assert_eq!(enemy(&state, ice).effective_armor(), 7);
    assert_eq!(enemy(&state, ice).effective_attack(), Some(7));
    assert_eq!(enemy(&state, altem).effective_armor(), 9);
    assert_eq!(enemy(&state, altem).effective_attack(), Some(5));
}

// C12 — MKUE p. 18 ; p. 10, 1.c et 1.d ; Compendium, *Cities* S4 : Brutal et Toxique ensemble, pour
// la créature invoquée aussi.
#[test]
fn red_and_green_megapolis_adds_both_abilities() {
    use EnemyAbility::{Brutal, Poison};
    let gargoyle = token(Enemy::Gargoyle, 1);
    let illusionists = token(Enemy::Illusionists, 1);
    // Les Minotaures et la première Gargouille sont sur la cité : la seconde est en tête de pile.
    let left = vec![
        gargoyle,
        token(Enemy::Minotaur, 1),
        token(Enemy::Minotaur, 2),
    ];
    let state = colored_assault(TileId::Core(8), left, BasicColor::Green, vec![illusionists]);
    let foe = enemy(&state, gargoyle);
    assert_eq!(foe.city_abilities(), [Brutal, Poison]);
    assert_eq!(foe.damage(), Some(10));
    assert!(foe.has_ability(Poison));
    // Déjà brutal : il ne gagne que l'autre.
    assert_eq!(
        enemy(&state, token(Enemy::Minotaur, 1)).city_abilities(),
        [Poison]
    );
    let summoner = enemy(&to_block_phase(&state), illusionists);
    assert_eq!(summoner.attacker(), Some(token(Enemy::Gargoyle, 2)));
    assert_eq!(summoner.city_abilities(), [Brutal, Poison]);
    assert_eq!(summoner.damage(), Some(10));
}

// C13 — MKUE p. 10, 1.a et 3.d ; Compendium, *Cities* S23 : les Boucliers restent, la figurine
// revient ; un nouvel assaut, par l'autre moitié, ne combat que les restants.
#[test]
fn megapolis_keeps_shields_from_either_side() {
    let beaten = [token(Enemy::FireMages, 1), guardsmen()];
    let state = defeating(&assaulting(&standing(NEAR_BOTH), RIGHT_HALF), &beaten);
    let events = events_of(&state, &Action::EndCombat);
    assert_eq!(
        events,
        [
            Event::CombatEnded { player: SOLO },
            shield(beaten[0]),
            shield(beaten[1]),
            Event::HeroWithdrew {
                player: SOLO,
                from: RIGHT_HALF,
                to: NEAR_BOTH,
            },
        ]
    );
    let after = events.iter().fold(state, apply);
    assert_eq!(after.figure(SOLO), Some(NEAR_BOTH));
    let city = after.city(RIGHT_HALF).expect("la Mégapole");
    assert_eq!(city.shields, [SOLO, SOLO]);
    assert!(!city.is_conquered());

    // Il n'en reste qu'à gauche : entrer à droite les combat tous.
    let mut decor = standing(NEAR_RIGHT);
    decor.defenders = vec![token(Enemy::IceMages, 1), token(Enemy::Freezers, 1)];
    if let Some(right) = &mut decor.right {
        right.defenders.clear();
    }
    let state = done(&marching(&decor), move_to(RIGHT_HALF));
    assert!(!state.city(CITY).expect("la Mégapole").is_conquered());
    assert_eq!(view(&state, SOLO).enemies_to_fight, [CITY]);
    let state = done(&state, Action::StartCombat);
    assert_eq!(fought(&state), decor.defenders);
}

// C13 — MKUE p. 10, 3.d : toute la moitié gauche vaincue, il en reste à droite : pas de conquête.
#[test]
fn megapolis_stands_while_either_half_is_defended() {
    for (beaten, left) in [
        (blue_defenders(), green_defenders()),
        (green_defenders(), blue_defenders()),
    ] {
        let state = defeating(&assaulting(&standing(NEAR_BOTH), CITY), &beaten);
        let events = events_of(&state, &Action::EndCombat);
        let withdrawal = Event::HeroWithdrew {
            player: SOLO,
            from: CITY,
            to: NEAR_BOTH,
        };
        assert_eq!(events.last(), Some(&withdrawal), "il reste {left:?}");
    }
}

// C14 — MKUE p. 18 ; p. 10, *City Assaults* 2 : une seule conquête, des deux cases.
#[test]
fn megapolis_falls_as_one_city() {
    let state = defeating(
        &assaulting(&standing(NEAR_BOTH), RIGHT_HALF),
        &both_garrisons(),
    );
    let events = events_of(&state, &Action::EndCombat);
    let mut expected = vec![Event::CombatEnded { player: SOLO }];
    expected.extend(both_garrisons().into_iter().map(shield));
    expected.push(Event::CityConquered {
        hex: CITY,
        leader: SOLO,
    });
    assert_eq!(events, expected);
    let after = events.iter().fold(state, apply);
    assert_eq!(after.figure(SOLO), Some(RIGHT_HALF));
    let conquered = after.conquered_sites();
    for half in [CITY, RIGHT_HALF] {
        assert!(after.is_conquered(half));
        assert!(is_safe_space(after.map(), half, &conquered), "{half:?}");
        let city = after.city(half).expect("la Mégapole");
        assert_eq!((city.shields.len(), city.leader), (6, Some(SOLO)));
    }
    assert_eq!(after.cities().len(), 1);

    // Spec 062, L1 : sans aucun défenseur, conquise en entrant, par la droite aussi.
    let mut empty = standing(NEAR_RIGHT);
    empty.defenders.clear();
    if let Some(right) = &mut empty.right {
        right.defenders.clear();
    }
    let events = events_of(&marching(&empty), &move_to(RIGHT_HALF));
    assert!(events.contains(&Event::CityConquered {
        hex: CITY,
        leader: SOLO,
    }));
}

// C15 — Spec 062, C18 ; carte *Underground Travel* : l'une ou l'autre moitié, toute la garnison.
#[test]
fn underground_attack_reaches_either_half() {
    let underground = CardId::new(DeedCard::Spell(Spell::UndergroundTravel), 1);
    let mut events = City {
        time: TimeOfDay::Night,
        hand: vec![underground],
        ..standing(VILLAGE)
    }
    .events();
    events.push(Event::ManaTokenGained {
        player: SOLO,
        color: ManaColor::Black,
    });
    let state = state_of(&events);
    for half in [CITY, RIGHT_HALF] {
        let cast = legal_actions(&state, SOLO)
            .into_iter()
            .find(|action| {
                matches!(action, Action::PlayCard {
                    play: CardPlay::Cast { black: Some(_), targets, .. }, ..
                } if targets.destination == Some(half))
            })
            .unwrap_or_else(|| panic!("Attaque souterraine vers {half:?}"));
        let state = done(&state, cast);
        assert_eq!(state.figure(SOLO), Some(half));
        let state = done(&state, Action::StartCombat);
        assert_eq!(fought(&state), both_garrisons());
        // Le site est ignoré, pas les bonus de la Mégapole.
        let combat = state.combat(SOLO).expect("combat de l'assaut");
        assert!(combat.enemies.iter().all(|enemy| !enemy.site_fortified));
        assert!(combat.enemies.iter().all(|enemy| enemy.city.is_some()));
    }
}

// --- Assaut coopératif ---

/// Une Mégapole bleue et verte (4 + 4) ajoutée à l'état : sa garnison, face visible, `Grey, Violet,
/// White` à gauche et `Grey, Brown, White` à droite, avec une tuile de plus à l'est.
fn with_megapolis(mut state: GameState) -> GameState {
    let east = (3..=11)
        .map(TileId::Countryside)
        .find(|&free| state.map().tiles().all(|(_, tile)| tile != free))
        .expect("une tuile de campagne libre");
    let decor = [
        Event::TileRevealed {
            tile: east,
            position: KEEP_POSITION,
        },
        Event::TileRevealed {
            tile: TileId::Core(6),
            position: CITY_POSITION,
        },
        Event::CityPlaced {
            hex: CITY,
            color: BasicColor::Blue,
            level: 4,
        },
        Event::MegapolisPlaced {
            city: CITY,
            hex: RIGHT_HALF,
            color: BasicColor::Green,
            level: 4,
        },
    ];
    state = decor.iter().fold(state, apply);
    for (hex, color) in [(CITY, BasicColor::Blue), (RIGHT_HALF, BasicColor::Green)] {
        for &pile in GameContent::embedded().city_garrison(color, 4) {
            let token = state.enemy_pile(pile)[0];
            state = apply(state, &Event::DefenderPlaced { token, hex });
        }
        for token in state.enemy_tokens_at(hex).to_vec() {
            state = apply(state, &Event::EnemyTokenRevealed { hex, token });
        }
    }
    state
}

/// Coopération éclair à deux, au tour de Léa, voisine de la seule moitié gauche ; Sam sur `sam`.
fn blitz_cooperation(sam: Hex) -> GameState {
    let scenario = Scenario::blitz_cooperation()
        .with_megapolis(8)
        .expect("deux cités");
    let state = apply(
        cooperatif::start(scenario, 2),
        &Event::DummyTacticDrawn {
            tactic: Tactic::Planning,
        },
    );
    let state = cooperatif::take(&state, SAM, Tactic::GreatStart);
    let state = cooperatif::take(&state, LEA, Tactic::EarlyBird);
    let state = with_megapolis(state);
    cooperatif::placed(&cooperatif::placed(&state, LEA, NEAR_CITY), SAM, sam)
}

fn whole_garrison(state: &GameState) -> Vec<EnemyToken> {
    [CITY, RIGHT_HALF]
        .iter()
        .flat_map(|&hex| state.enemy_tokens_at(hex).to_vec())
        .collect()
}

/// Léa propose trois ennemis chacun, Sam accepte : à Léa d'entrer.
fn accepted(state: &GameState) -> GameState {
    let state = cooperatif::act(state, cooperatif::propose(&[(LEA, 3), (SAM, 3)]));
    cooperatif::act(&state, cooperatif::ACCEPT)
}

/// Les cases où `player`, avec ses points de mouvement, peut entrer par un pas.
fn steps(state: &GameState, player: PlayerId) -> Vec<Hex> {
    legal_actions(state, player)
        .into_iter()
        .filter_map(|action| match action {
            Action::MoveHero { to } => Some(to),
            _ => None,
        })
        .collect()
}

/// Le participant en cours entre dans `half`, combat, vainc les `beaten` premiers de ses ennemis et
/// finit le combat.
fn coop_fight(state: &GameState, half: Hex, beaten: usize) -> (Vec<Event>, GameState) {
    let player = cooperatif::picker(state);
    let state = cooperatif::act(&cooperatif::move_points(state, 2), move_to(half));
    let state = cooperatif::act(&state, Action::StartCombat);
    let share = cooperatif::share_of(&state, player);
    let combat = state.combat(player).expect("combat");
    let mut fighting: Vec<EnemyToken> = combat.enemies.iter().map(|enemy| enemy.token).collect();
    let mut expected = share.clone();
    fighting.sort();
    expected.sort();
    assert_eq!(fighting, expected, "sa part, sur les deux moitiés");
    let phase = Event::CombatPhaseStarted {
        player,
        phase: CombatPhase::Attack,
    };
    let state = share[..beaten]
        .iter()
        .map(|&token| Event::EnemiesDefeated {
            player,
            enemies: vec![token],
            fame: 0,
        })
        .fold(apply(state, &phase), |state, event| apply(state, &event));
    let events = cooperatif::events_of(&state, &Action::EndCombat);
    let state = events.iter().fold(state, apply);
    (events, state)
}

// C16 — MKUE p. 18 ; p. 13, 2.d et 5 : chacun à côté d'une moitié, une seule proposition ; les parts
// sont tirées sur toute la garnison.
#[test]
fn cooperative_assault_from_both_sides() {
    let state = blitz_cooperation(BELOW_RIGHT);
    assert_eq!(
        cooperatif::proposals(&state, LEA),
        (1..=5)
            .map(|count| cooperatif::propose(&[(LEA, count), (SAM, 6 - count)]))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        view(&state, LEA).cooperative_assault_offers,
        [CooperativeAssaultOffer {
            city: CITY,
            color: BasicColor::Blue,
            level: 8,
            defenders: 6,
            partners: vec![SAM],
            by_spell: false,
        }]
    );
    let garrison: BTreeSet<EnemyToken> = whole_garrison(&state).into_iter().collect();
    let state = accepted(&state);
    let (lea, sam) = (
        cooperatif::share_of(&state, LEA),
        cooperatif::share_of(&state, SAM),
    );
    assert_eq!((lea.len(), sam.len()), (3, 3));
    assert_eq!(
        lea.into_iter().chain(sam).collect::<BTreeSet<_>>(),
        garrison
    );
    // Voisin de la seule moitié droite, on propose aussi.
    let from_right = cooperatif::placed(
        &cooperatif::placed(&blitz_cooperation(NEAR_CITY), LEA, FAR_AWAY),
        LEA,
        BELOW_RIGHT,
    );
    assert_eq!(cooperatif::proposals(&from_right, LEA).len(), 5);
}

/// Le portail, loin de tout.
const FAR_AWAY: Hex = Hex::ORIGIN;

// C17 — MKUE p. 13, 6 et 7 : chacun par sa moitié ; il reste des défenseurs, chacun revient à sa case.
#[test]
fn cooperative_participants_enter_their_own_side() {
    let state = accepted(&blitz_cooperation(BELOW_RIGHT));
    assert_eq!(steps(&cooperatif::move_points(&state, 2), LEA), [CITY]);
    let (_, state) = coop_fight(&state, CITY, 2);
    assert_eq!(cooperatif::picker(&state), SAM);
    assert_eq!(
        steps(&cooperatif::move_points(&state, 2), SAM),
        [RIGHT_HALF]
    );
    let (events, state) = coop_fight(&state, RIGHT_HALF, 3);
    let withdrawals: Vec<&Event> = events
        .iter()
        .filter(|event| matches!(event, Event::HeroWithdrew { .. }))
        .collect();
    assert_eq!(
        withdrawals,
        [
            &Event::HeroWithdrew {
                player: LEA,
                from: CITY,
                to: NEAR_CITY,
            },
            &Event::HeroWithdrew {
                player: SAM,
                from: RIGHT_HALF,
                to: BELOW_RIGHT,
            },
        ]
    );
    assert_eq!(state.figure(LEA), Some(NEAR_CITY));
    assert_eq!(state.figure(SAM), Some(BELOW_RIGHT));
    let city = state.city(RIGHT_HALF).expect("la Mégapole");
    assert_eq!((city.shields_of(LEA), city.shields_of(SAM)), (2, 3));

    // Tous vaincus : une conquête, chacun dans sa moitié.
    let (_, state) = coop_fight(&accepted(&blitz_cooperation(BELOW_RIGHT)), CITY, 3);
    let (events, state) = coop_fight(&state, RIGHT_HALF, 3);
    let conquered: Vec<&Event> = events
        .iter()
        .filter(|event| matches!(event, Event::CityConquered { .. }))
        .collect();
    assert_eq!(
        conquered,
        [&Event::CityConquered {
            hex: CITY,
            leader: LEA,
        }]
    );
    assert_eq!(state.figure(LEA), Some(CITY));
    assert_eq!(state.figure(SAM), Some(RIGHT_HALF));
}

// C17 — MKUE p. 13, 6.d : voisin des deux moitiés, l'une ou l'autre, même celle où l'allié est entré.
#[test]
fn cooperative_participant_next_to_both_halves_may_choose() {
    // Un ennemi errant voisin de Sam et de cette moitié : l'allié qui s'y trouve ne l'empêche pas d'entrer.
    for (lea, half, rampaging) in [
        (NEAR_CITY, CITY, Hex::new(4, -6)),
        (BELOW_RIGHT, RIGHT_HALF, Hex::new(6, -6)),
    ] {
        let beside = cooperatif::placed(&blitz_cooperation(NEAR_BOTH), LEA, lea);
        let token = beside.enemy_pile(EnemyColor::Green)[0];
        let errant = Event::EnemyTokenPlaced {
            hex: rampaging,
            token,
        };
        let beside = apply(beside, &errant);
        let (_, state) = coop_fight(&accepted(&beside), half, 3);
        let steps: BTreeSet<Hex> = steps(&cooperatif::move_points(&state, 2), SAM)
            .into_iter()
            .collect();
        assert_eq!(steps, BTreeSet::from([CITY, RIGHT_HALF]), "{half:?}");
    }
}

// C16 — Spec #273 (MKUE p. 13, 2.c, note) : de loin, Attaque souterraine mène à l'une ou l'autre moitié.
#[test]
fn remote_initiator_reaches_either_half_underground() {
    let state = apply(
        cooperatif::remote(),
        &Event::MegapolisPlaced {
            city: CITY,
            hex: RIGHT_HALF,
            color: BasicColor::Green,
            level: 4,
        },
    );
    let megapolis = state.clone();
    // Du côté droit, hors de portée d'un pas.
    let far = cooperatif::placed(&state, LEA, VILLAGE);
    assert!(view(&far, LEA).cooperative_assault_offers[0].by_spell);
    let state = cooperatif::act(&far, cooperatif::propose(&[(LEA, 2), (SAM, 1)]));
    let state = cooperatif::act(&state, cooperatif::ACCEPT);
    let arrivals: BTreeSet<Hex> = cooperatif::flights(&state, LEA)
        .into_iter()
        .map(|(to, _)| to)
        .collect();
    assert_eq!(arrivals, BTreeSet::from([CITY, RIGHT_HALF]));
    let flight = cooperatif::flights(&state, LEA)
        .into_iter()
        .find(|(to, _)| *to == RIGHT_HALF)
        .expect("vers la droite")
        .1;
    let state = cooperatif::act(&state, flight);
    assert!(!view(&state, SAM).cooperative_by_spell);

    // De la tuile à l'est, la gauche est trop loin : la droite suffit pour proposer.
    let east = Event::TileRevealed {
        tile: TileId::Countryside(3),
        position: KEEP_POSITION,
    };
    let far = cooperatif::placed(&apply(megapolis, &east), LEA, Hex::new(6, -3));
    let halves: BTreeSet<Hex> = cooperatif::flights(&far, LEA)
        .into_iter()
        .map(|(to, _)| to)
        .filter(|to| [CITY, RIGHT_HALF].contains(to))
        .collect();
    assert_eq!(halves, BTreeSet::from([RIGHT_HALF]));
    assert!(view(&far, LEA).cooperative_assault_offers[0].by_spell);
}

// --- Mégapole conquise ---

/// Comme `conquered`, avec ces Boucliers du joueur, et `extra` posés après.
fn led(tile: TileId, right: BasicColor, figure: Hex, extra: Vec<Event>) -> GameState {
    let hand = City::default().hand;
    let mut events = conquered(tile, right, figure, hand);
    let conquest = events.pop().expect("la conquête");
    events.extend([gargoyle(), minotaur(), guardsmen(), monks()].map(shield));
    events.push(conquest);
    events.extend(extra);
    state_of(&events)
}

fn legal(state: &GameState) -> Vec<Action> {
    legal_actions(state, SOLO)
}

// C18 — MKUE p. 18 : d'une moitié à l'autre, 2 points, sans assaut ; un trajet les traverse.
#[test]
fn moving_between_halves_costs_two() {
    for (from, to) in [(CITY, RIGHT_HALF), (RIGHT_HALF, CITY)] {
        let state = led(TileId::Core(6), BasicColor::Green, from, Vec::new());
        let state = done(&state, basic(card(March, 1)));
        assert_eq!(
            events_of(&state, &move_to(to)),
            [Event::HeroMoved {
                player: SOLO,
                from,
                to,
                cost: 2,
            }]
        );
    }
    let state = led(TileId::Core(6), BasicColor::Green, NEAR_RIGHT, Vec::new());
    let state = done(&state, basic(card(March, 1)));
    let state = done(&state, basic(card(March, 2)));
    let steps: Vec<Hex> = events_of(&state, &Action::FollowRoute { to: CITY })
        .iter()
        .filter_map(|event| match event {
            Event::HeroMoved { to, cost: 2, .. } => Some(*to),
            _ => None,
        })
        .collect();
    assert_eq!(steps, [RIGHT_HALF, CITY]);
}

// C19 — MKUE p. 18 ; p. 7, 4 : on ne défie un ennemi errant que depuis la moitié voisine de lui.
#[test]
fn challenge_needs_the_adjacent_half() {
    for (figure, allowed) in [(CITY, false), (RIGHT_HALF, true)] {
        let state = City {
            defenders: Vec::new(),
            placed: vec![(prowlers(), BELOW_RIGHT)],
            right: Some(RightHalf {
                color: BasicColor::Green,
                level: 4,
                defenders: Vec::new(),
            }),
            ..standing(figure)
        }
        .state();
        let state = apply(
            state,
            &Event::CityConquered {
                hex: CITY,
                leader: SOLO,
            },
        );
        let state = done(&state, basic(card(March, 1)));
        assert_eq!(
            legal(&state).contains(&challenge(BELOW_RIGHT)),
            allowed,
            "{figure:?}"
        );
    }
}

fn spell(spell: Spell) -> CardId {
    CardId::new(DeedCard::Spell(spell), 1)
}

// C20 — MKUE p. 18 ; p. 8, 3.a et 4.e : des deux cases, le bonus de tous les Boucliers et les achats
// des deux couleurs.
#[test]
fn megapolis_sells_what_both_cities_sell() {
    let artifacts: Vec<CardId> = Artifact::ALL.map(artifact).to_vec();
    for figure in [CITY, RIGHT_HALF] {
        let mut extra = spell_offer(&[spell(Spell::Fireball)]);
        extra.extend(deal(CommonDeck::Artifacts, Offer::Spells, &artifacts, 0));
        let state = led(TileId::Core(6), BasicColor::Red, figure, extra);
        let state = done(&state, Action::Interact);
        assert_eq!(state.influence_points(SOLO), 4, "{figure:?}");
        let sells = |influence| {
            let legal = legal(&with_influence(&state, influence));
            let spells = legal
                .iter()
                .any(|action| matches!(action, Action::BuySpell { .. }));
            (spells, legal.contains(&Action::BuyArtifact))
        };
        // 6, 7, 11 puis 12 Influence.
        assert_eq!(sells(2), (false, false), "{figure:?}");
        assert_eq!(sells(3), (true, false), "{figure:?}");
        assert_eq!(sells(7), (true, false), "{figure:?}");
        assert_eq!(sells(8), (true, true), "{figure:?}");
    }
}

// C21 — MKUE p. 18 ; p. 8, 4.e : toutes les unités se recrutent des deux cases, avec les achats des
// cités verte et blanche ; les lieux vus de loin (spec #355) le disent aussi.
#[test]
fn white_half_recruits_from_either_space() {
    let unit = |unit| UnitCard::new(unit, 1);
    let offered = [unit(Unit::Catapults), unit(Unit::Foresters)];
    let actions = [
        advanced(AdvancedAction::IceShield),
        advanced(AdvancedAction::Agility),
    ];
    let mut extra = unit_events(&[], &offered);
    extra.push(Event::CommonDeckShuffled {
        deck: CommonDeck::EliteUnits,
        order: vec![CommonCard::Unit(unit(Unit::AltemGuardians))],
    });
    extra.extend(deal(
        CommonDeck::AdvancedActions,
        Offer::AdvancedActions,
        &actions,
        1,
    ));
    for figure in [CITY, RIGHT_HALF] {
        let state = led(TileId::Core(5), BasicColor::White, figure, extra.clone());
        let places = recruit_places(&view(&state, SOLO));
        for half in [CITY, RIGHT_HALF] {
            assert_eq!(places.get(&half), Some(&offered.to_vec()), "{half:?}");
        }
        let state = with_influence(&done(&state, Action::Interact), 9);
        let legal = legal(&state);
        let recruits: Vec<UnitCard> = legal
            .iter()
            .filter_map(|action| match action {
                Action::RecruitUnit { unit, .. } => Some(*unit),
                _ => None,
            })
            .collect();
        assert_eq!(recruits, offered, "{figure:?}");
        for purchase in [
            Action::AddEliteUnit,
            Action::BuyAdvancedAction { card: actions[0] },
            Action::BuyAdvancedActionFromDeck,
        ] {
            assert!(legal.contains(&purchase), "{purchase:?} sur {figure:?}");
        }
        // L'offre d'actions avancées se complète, comme dans la cité verte.
        let bought = events_of(&state, &Action::BuyAdvancedAction { card: actions[0] });
        assert!(bought.contains(&Event::OfferCardDealt {
            offer: Offer::AdvancedActions,
            card: CommonCard::Deed(actions[1]),
        }));
    }
}

// C22 — MKUE p. 18 ; p. 11, 7.b : à côté de l'une ou l'autre moitié, +2 pour le Seigneur, une fois.
#[test]
fn megapolis_hand_bonus_counts_once() {
    for (figure, bonus) in [
        (BELOW_RIGHT, 2),
        (NEAR_CITY, 2),
        (NEAR_BOTH, 2),
        (RIGHT_HALF, 2),
        (EAST_VILLAGE, 0),
    ] {
        let state = led(TileId::Core(6), BasicColor::Green, figure, Vec::new());
        assert_eq!(state.city_hand_bonus(SOLO), bonus, "{figure:?}");
        // Une carte jouée sur cinq : la main revient à la limite, 5 et le bonus.
        let state = done(&state, basic(card(March, 1)));
        let drawn = events_of(
            &state,
            &Action::EndTurn {
                discard: Vec::new(),
                reclaim: None,
                glade: None,
                steady_tempo: false,
            },
        )
        .iter()
        .filter(|event| matches!(event, Event::CardDrawn { .. }))
        .count();
        assert_eq!(drawn, 1 + bonus, "{figure:?}");
    }
}

// C23 — MKUE p. 18 ; p. 19, *Scoring* ; p. 10, *City Assaults* 2.a : un Seigneur et un décompte pour
// les deux moitiés.
#[test]
fn megapolis_has_one_leader_and_scores_once() {
    let scenario = Scenario::blitz_conquest()
        .with_megapolis(8)
        .expect("deux cités");
    let mut state = cooperatif::start(scenario, 2);
    for _ in 0..2 {
        let tactic = match cooperatif::picker(&state) {
            LEA => Tactic::EarlyBird,
            _ => Tactic::GreatStart,
        };
        state = cooperatif::take(&state, cooperatif::picker(&state), tactic);
    }
    // Sam a posé le premier Bouclier ; il ne reste qu'un défenseur, à droite, que Léa vainc.
    let state = with_megapolis(state);
    let last = *state
        .enemy_tokens_at(RIGHT_HALF)
        .last()
        .expect("un défenseur");
    let state = whole_garrison(&state)
        .into_iter()
        .filter(|&token| token != last)
        .zip([SAM, LEA, LEA, SAM, SAM])
        .fold(state, |state, (enemy, player)| {
            let hex = CITY;
            let beaten = [
                Event::EnemyTokenDiscarded {
                    hex: if state.enemy_tokens_at(CITY).contains(&enemy) {
                        CITY
                    } else {
                        RIGHT_HALF
                    },
                    token: enemy,
                },
                Event::CityShieldPlaced { player, hex, enemy },
            ];
            beaten.iter().fold(state, apply)
        });
    assert_eq!(whole_garrison(&state), [last]);
    let state = cooperatif::placed(&state, LEA, NEAR_CITY);
    let state = cooperatif::act(&cooperatif::move_points(&state, 2), move_to(CITY));
    let state = cooperatif::act(&state, Action::StartCombat);
    let state = [
        Event::CombatPhaseStarted {
            player: LEA,
            phase: CombatPhase::Attack,
        },
        Event::EnemiesDefeated {
            player: LEA,
            enemies: vec![last],
            fame: 0,
        },
    ]
    .iter()
    .fold(state, apply);
    let events = cooperatif::events_of(&state, &Action::EndCombat);
    assert!(events.contains(&Event::CityConquered {
        hex: CITY,
        leader: SAM,
    }));
    let state = events.iter().fold(state, apply);
    let points = |player| {
        final_score(&state, player)
            .cities
            .map(|cities| cities.points())
    };
    assert_eq!((points(SAM), points(LEA)), (Some(7), Some(4)));
}

// C24 — MKUE p. 18 et 19 : la Mégapole est la seconde des deux cités ; prise, le dernier tour.
#[test]
fn megapolis_ends_the_conquest_as_one_city() {
    let scenario = Scenario::solo_conquest()
        .without_dummy()
        .with_megapolis(8)
        .expect("deux cités");
    let elsewhere = Hex::new(30, -30);
    let mut events = City {
        scenario,
        ..standing(NEAR_BOTH)
    }
    .events();
    events.extend([
        Event::CityPlaced {
            hex: elsewhere,
            color: BasicColor::Red,
            level: 5,
        },
        Event::CityConquered {
            hex: elsewhere,
            leader: SOLO,
        },
    ]);
    let progress = |state: &GameState| {
        let conquest = view(state, SOLO).conquest.expect("une conquête");
        (conquest.conquered, conquest.cities)
    };
    let state = state_of(&events);
    assert_eq!(progress(&state), (1, 2));
    let state = done(&done(&state, basic(card(March, 1))), move_to(RIGHT_HALF));
    let state = done(&state, Action::StartCombat);
    let state = defeating(&state, &both_garrisons());
    let events = events_of(&state, &Action::EndCombat);
    assert!(events.contains(&Event::LastTurnAnnounced { player: SOLO }));
    let state = events.iter().fold(state, apply);
    assert_eq!(progress(&state), (2, 2));
    let conquest = final_score(&state, SOLO).conquest.expect("le décompte");
    assert_eq!((conquest.conquered, conquest.cities), (2, 2));
}
