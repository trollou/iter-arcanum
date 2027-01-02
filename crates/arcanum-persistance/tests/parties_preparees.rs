//! Parties préparées pour la vérification à l'œil (issue privée 64, `docs/verification-manuelle.md`) :
//! des sauvegardes ordinaires (spec 024) construites événement par événement, versionnées dans
//! `scripts/parties/` et chargées par `scripts/verif-manuelle.sh charger <nom>`.
//!
//! Si un test échoue après un changement voulu (format des événements, contenu), régénérer avec
//! `ARCANUM_REGENERER_DOCS=1 cargo test -p arcanum-persistance --test parties_preparees match` et relire le diff
//! (`match` : sans les tests de chargement, qui liraient un fichier à moitié écrit).

use std::fs;
use std::path::PathBuf;

use arcanum_core::{
    Action, BasicAction, BasicColor, CardId, EnemyToken, Event, EventLog, GameConfig,
    GameEndReason, GameRngs, GameRunner, GameState, Hex, PlayerId, RngPositions, Scenario,
    ScenarioId, TileId, TilePosition, TurnFact, Unit, UnitCard, apply, decide, legal_actions,
    new_game, view,
};
use arcanum_persistance::scores::{self, CityLevelRecord, Outcome, ScoreRecord, ScoreRecordPlayer};
use arcanum_persistance::{GameId, SaveGame, load, save};

// L'arène des tests de combat d'arcanum-core, partagée plutôt que recopiée (bilan de la spec 032).
#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;
use arene::*;

use BasicAction::*;

/// Date des parties préparées : fixe, pour que le fichier ne change pas à chaque génération.
const SAVED_AT: &str = "2026-01-01T00:00:00+00:00";

/// Une compétence du héros dans une partie en solo : la compétitive n'y est pas (spec #206).
fn solo_skill(skill: arcanum_core::Skill, hero: arcanum_core::Hero) -> bool {
    skill.hero() == hero && !skill.definition().competitive
}

/// La vraie mise en place du bac à sable avec Arythea, graine 0 : la configuration, ses
/// événements et les positions des générateurs après elle. La suite d'une partie préparée tire
/// ainsi le même hasard qu'après cette mise en place (spec 038).
fn sandbox_setup() -> (GameConfig, Vec<Event>, RngPositions) {
    let config = arythea_config();
    let mut rngs = config.rngs();
    let events = new_game(&config, &mut rngs);
    (config, events, rngs.positions())
}

/// Bac à sable avec Arythea, de jour, au début du premier tour : tuiles de campagne 1 et 2,
/// toute la pioche de tuiles,
/// figurine sur `figure`, main `hand` (le deck de départ derrière), source verte, rouge, bleue
/// et blanche, les jetons `placed` sur leurs cases (pris en tête de leur pile).
fn arena(figure: Hex, hand: &[CardId], placed: &[(EnemyToken, Hex)]) -> Vec<Event> {
    let (_, setup, _) = sandbox_setup();
    // La pioche de tuiles de la vraie mise en place, pour pouvoir explorer.
    let tiles = setup
        .iter()
        .find_map(|event| match event {
            Event::TileDeckFormed { order } => Some(order.clone()),
            _ => None,
        })
        .expect("la mise en place forme la pioche de tuiles");
    // Rangée par numéro (MKUE p. 18) : les deux premières sont les tuiles de campagne 1 et 2.
    assert_eq!(tiles[..2], [TileId::Countryside(1), TileId::Countryside(2)]);
    arena_events(figure, hand, placed, &tiles[2..])
}

/// Les offres de la vraie mise en place du bac à sable (spec 050) : l'arène n'en a pas.
fn sandbox_offers() -> Vec<Event> {
    let (_, setup, _) = sandbox_setup();
    setup
        .into_iter()
        .filter(|event| {
            matches!(
                event,
                Event::CommonDeckShuffled { .. } | Event::OfferCardDealt { .. }
            )
        })
        .collect()
}

/// Issue privée 296 : le début du tour en cours, après les événements qui posent la situation (cristaux,
/// unités, sites conquis avant ce tour…), qui sans lui s'afficheraient dans « Ce tour ».
const TURN_STARTED: Event = Event::TurnStarted {
    player: SOLO,
    turn: 1,
};

/// La situation posée par `events`, au début du tour en cours (issue privée 296).
fn turn_start(mut events: Vec<Event>) -> Vec<Event> {
    events.push(TURN_STARTED);
    events
}

/// Issue privée 296 : la gloire et le niveau posés d'avance, fin de tour comprise, pour que les
/// niveaux gagnés (spec 035) ne soient plus en attente ; le tour en cours commence ensuite par
/// `turn_start`. Seulement juste après la mise en place : la fin du tour vide aussi la zone de
/// jeu, les jetons de mana et le combat.
fn settled_progress(fame: u32, level: u8) -> Vec<Event> {
    let mut events = progress(fame, level);
    events.push(Event::TurnEnded { player: SOLO });
    events
}

/// Issue privée 296 : la conquête de la seule partie posée « ce tour » (la ruine des récompenses), après
/// le début du tour ; le reste de la situation avant lui.
fn conquered_this_turn(events: &mut Vec<Event>) {
    let at = events
        .iter()
        .position(|event| matches!(event, Event::SiteConquered { .. }))
        .expect("une conquête posée");
    let conquest = events.remove(at);
    events.push(TURN_STARTED);
    events.push(conquest);
}

/// Spec 041 : bac à sable, campagnes 3 en 2A, 4 en 2B et 5 en A + B (orques sur leurs cases),
/// figurine sur le monastère ; les offres d'actions avancées et de sorts de la vraie mise en place,
/// trois unités et l'action avancée du monastère dans l'offre d'unités, Paysans dans la zone.
fn monastery() -> Vec<Event> {
    let mut events = arena(
        MONASTERY,
        &[
            card(Promise, 1),
            card(Threaten, 1),
            card(Rage, 1),
            card(Determination, 1),
            wound(1),
        ],
        &[(prowlers(), Hex::new(5, -5)), (diggers(), Hex::new(1, -6))],
    );
    for (tile, (i, j)) in [(3, (2, 0)), (4, (0, 2)), (5, (1, 1))] {
        events.push(Event::TileRevealed {
            tile: TileId::Countryside(tile),
            position: TilePosition::from_lattice(i, j),
        });
    }
    let offers: Vec<Event> = sandbox_offers()
        .into_iter()
        .filter(|event| match event {
            Event::CommonDeckShuffled { deck, .. } => !matches!(
                deck,
                arcanum_core::CommonDeck::RegularUnits | arcanum_core::CommonDeck::EliteUnits
            ),
            Event::OfferCardDealt { offer, .. } => *offer != arcanum_core::Offer::Units,
            _ => true,
        })
        .collect();
    events.extend(offers);
    events.extend(unit_events(
        &[UnitCard::new(Unit::Peasants, 1)],
        &[
            UnitCard::new(Unit::Herbalists, 1),
            UnitCard::new(Unit::NorthernMonks, 1),
            UnitCard::new(Unit::Foresters, 1),
        ],
    ));
    let state = events.iter().fold(GameState::default(), apply);
    let top = state.common_deck(arcanum_core::CommonDeck::AdvancedActions)[0];
    events.push(Event::OfferCardDealt {
        offer: arcanum_core::Offer::Units,
        card: top,
    });
    events
}

/// Spec 043 : bac à sable, campagnes 3 en 2A et 4 en 2B explorées, figurine sur `figure`, main
/// `hand` ; les `defenders` posés face cachée sur leur site, puis les sites `conquered` (avant les
/// tuiles : pas de récompense sort due).
fn fortified(
    figure: Hex,
    hand: &[CardId],
    defenders: &[(EnemyToken, Hex)],
    conquered: &[Hex],
) -> Vec<Event> {
    let mut events: Vec<Event> = arena(figure, hand, defenders)
        .into_iter()
        .map(|event| match event {
            Event::EnemyTokenPlaced { token, hex } => Event::DefenderPlaced { token, hex },
            other => other,
        })
        .collect();
    events.extend(
        conquered
            .iter()
            .map(|&hex| Event::SiteConquered { player: SOLO, hex }),
    );
    for (tile, position) in [(3, KEEP_POSITION), (4, MAGE_TOWER_POSITION)] {
        events.push(Event::TileRevealed {
            tile: TileId::Countryside(tile),
            position,
        });
    }
    events
}

/// Les mêmes événements, la partie jouée avec la graine `seed` : seul le hasard à venir change
/// (spec 044, dés de récompense du Sombre Terrier).
fn with_seed(events: Vec<Event>, seed: u64) -> Vec<Event> {
    events
        .into_iter()
        .map(|event| match event {
            Event::GameStarted { config } => Event::GameStarted {
                config: GameConfig { seed, ..config },
            },
            other => other,
        })
        .collect()
}

/// Spec 062 : les offres de la vraie mise en place sans celle des unités ni ses pioches, puis
/// `owned` dans la zone des unités et `offer` dans l'offre d'unités (et la pioche d'élites, sauf
/// celles de l'offre, pour la cité blanche).
fn city_offers(owned: &[UnitCard], offer: &[UnitCard]) -> Vec<Event> {
    let mut events: Vec<Event> = sandbox_offers()
        .into_iter()
        .filter(|event| match event {
            Event::CommonDeckShuffled { deck, .. } => !matches!(
                deck,
                arcanum_core::CommonDeck::RegularUnits | arcanum_core::CommonDeck::EliteUnits
            ),
            Event::OfferCardDealt { offer, .. } => *offer != arcanum_core::Offer::Units,
            _ => true,
        })
        .collect();
    events.extend(unit_events(owned, offer));
    let elites: Vec<arcanum_core::CommonCard> =
        [Unit::AmotepGunners, Unit::AltemGuardians, Unit::AltemMages]
            .into_iter()
            .map(|unit| arcanum_core::CommonCard::Unit(UnitCard::new(unit, 2)))
            .collect();
    events.push(Event::CommonDeckShuffled {
        deck: arcanum_core::CommonDeck::EliteUnits,
        order: elites,
    });
    events
}

fn crystals(colors: &[BasicColor]) -> Vec<Event> {
    colors
        .iter()
        .map(|&color| Event::CrystalGained {
            player: SOLO,
            color,
        })
        .collect()
}

/// Spec 062 : la cité de `tile` conquise (3 Boucliers, le joueur Seigneur), figurine dessus, main
/// Promesse, Menace, Marche, Rage, Détermination ; les offres de la vraie mise en place, Bûcherons
/// et Catapultes dans l'offre d'unités ; un cristal blanc et un rouge.
fn conquered_city(tile: TileId) -> Vec<Event> {
    let mut events = City {
        tile,
        figure: CITY,
        hand: conquered_city_hand(),
        defenders: Vec::new(),
        ..City::default()
    }
    .events();
    events.extend((0..3).map(|_| Event::CityShieldPlaced {
        player: SOLO,
        hex: CITY,
        enemy: guardsmen(),
    }));
    events.push(Event::CityConquered {
        hex: CITY,
        leader: SOLO,
    });
    events.extend(conquered_city_offers());
    events.extend(crystals(&[BasicColor::White, BasicColor::Red]));
    turn_start(events)
}

fn conquered_city_hand() -> Vec<CardId> {
    vec![
        card(Promise, 1),
        card(Threaten, 1),
        card(March, 1),
        card(Rage, 1),
        card(Determination, 1),
    ]
}

fn conquered_city_offers() -> Vec<Event> {
    city_offers(
        &[],
        &[
            UnitCard::new(Unit::Foresters, 1),
            UnitCard::new(Unit::Catapults, 1),
        ],
    )
}

fn conquered_city_check(runner: &GameRunner) {
    let state = runner.state();
    assert_eq!(state.figure(SOLO), Some(CITY));
    assert!(
        state
            .city(CITY)
            .is_some_and(|city| city.is_conquered() && city.shields.len() == 3)
    );
    assert!(legal_actions(state, SOLO).contains(&Action::Interact));
}

/// Une partie préparée : son nom de fichier, ses événements et ce qu'elle promet au chargement.
struct Prepared {
    name: &'static str,
    events: Vec<Event>,
    /// Les positions des générateurs après la construction, quand elle a tiré du hasard ; sinon
    /// celles de la mise en place.
    rngs: Option<RngPositions>,
    check: fn(&GameRunner),
}

/// Spec #6 : Tovak sur la plaine à l'O du village, de jour, hors combat ; Effet maximum, Instinct,
/// Concentration, Tranquillité, Marche et Endurance en main, le deck de départ derrière ; un
/// cristal rouge.
fn maximal_effect_decor() -> Vec<Event> {
    let mut events = Sandbox {
        hero: arcanum_core::Hero::Tovak,
        figure: Some(PLAIN_W),
        hand: vec![
            advanced(arcanum_core::AdvancedAction::MaximalEffect),
            card(Instinct, 1),
            card(Concentration, 1),
            card(Tranquility, 1),
            card(March, 1),
            card(Stamina, 1),
        ],
        ..Sandbox::default()
    }
    .events();
    // Le deck remélangé, Promesse et Marche dessus : Tranquillité renforcée les pioche, et leurs
    // effets renforcés, qui servent hors combat, sont proposés en répétition 2 (C13).
    let state = events.iter().fold(GameState::default(), apply);
    let mut order = state.deck(SOLO).to_vec();
    let on_top = [card(Promise, 1).card(), card(March, 1).card()];
    order.sort_by_key(|deck_card| !on_top.contains(&deck_card.card()));
    events.push(Event::DeckReshuffled {
        player: SOLO,
        order,
    });
    events.push(Event::CrystalGained {
        player: SOLO,
        color: BasicColor::Red,
    });
    turn_start(events)
}

/// Effet maximum renforcé se joue avec Concentration et avec Instinct.
fn maximal_effect_check(runner: &GameRunner) {
    use arcanum_core::CardPlay;
    let maximal = advanced(arcanum_core::AdvancedAction::MaximalEffect);
    let strong_targets: Vec<CardId> = legal_actions(runner.state(), SOLO)
        .into_iter()
        .filter_map(|action| match action {
            Action::PlayCard {
                card,
                play:
                    CardPlay::Strong {
                        with: Some(target), ..
                    },
            } if card == maximal => Some(target.card),
            _ => None,
        })
        .collect();
    assert_eq!(runner.state().hero(SOLO), Some(arcanum_core::Hero::Tovak));
    assert!(strong_targets.contains(&card(Concentration, 1)));
    assert!(strong_targets.contains(&card(Instinct, 1)));
}

/// Spec 044, issue privée 131 : la fenêtre de la couleur du cristal est longue à atteindre en jouant (deux
/// monstres marron dans le même combat) ; la partie s'arrête donc juste devant. Sombre Terrier
/// conquis ce tour (ses jetons vaincus), Marche jouée de côté, fin du tour lancée avec la graine 15 :
/// dé rouge (cristal rouge), dé or, et le choix de la couleur attend ; ensuite, deux artefacts tirés. Rend aussi les positions des
/// générateurs, pour que le dernier dé (blanc) suive au chargement.
fn spawning_grounds_won() -> (Vec<Event>, RngPositions) {
    let mut events = with_seed(
        Adventure {
            figure: SPAWNING_GROUNDS,
            hand: vec![
                card(Rage, 1),
                card(Determination, 1),
                card(Swiftness, 1),
                card(Stamina, 1),
                card(March, 1),
            ],
            owned: vec![UnitCard::new(Unit::UtemSwordsmen, 1)],
            ..Adventure::default()
        }
        .events(),
        15,
    );
    // La pioche d'artefacts de la vraie mise en place : le Sombre Terrier en fait tirer deux.
    events.extend(sandbox_offers().into_iter().filter(|event| {
        matches!(
            event,
            Event::CommonDeckShuffled {
                deck: arcanum_core::CommonDeck::Artifacts,
                ..
            }
        )
    }));
    events.push(TURN_STARTED);
    events.push(Event::SiteConquered {
        player: SOLO,
        hex: SPAWNING_GROUNDS,
    });
    let mut state = events.iter().fold(GameState::default(), apply);
    let mut rngs = GameRngs::resume(15, &sandbox_setup().2);
    let mut play = |state: &mut GameState, action: Action| {
        let produced = decide(state, SOLO, &action, &mut rngs)
            .unwrap_or_else(|error| panic!("{action:?} doit être légale : {error:?}"));
        *state = produced.iter().fold(state.clone(), apply);
        events.extend(produced);
    };
    play(&mut state, sideways(card(March, 1)));
    let end_turn = legal_actions(&state, SOLO)
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { .. }))
        .expect("finir le tour est légal");
    play(&mut state, end_turn);
    (events, rngs.positions())
}

/// Spec 045, issue privée 131 : la ruine grise et violette (7, −5) conquise ce tour, les Paysans au seul
/// jeton de commandement, Forestiers et Herboristes dans l'offre ; Marche jouée de côté et fin du
/// tour lancée : la partie s'arrête sur le choix de l'unité de la récompense.
fn ruin_unit_reward() -> (Vec<Event>, RngPositions) {
    let mut events = Ruins {
        token: arcanum_core::RuinToken::GreyViolet,
        conquered: true,
        hand: vec![
            card(March, 1),
            card(Rage, 1),
            card(Determination, 1),
            card(Swiftness, 1),
            card(Stamina, 1),
        ],
        owned: vec![UnitCard::new(Unit::Peasants, 1)],
        offer: vec![
            UnitCard::new(Unit::Foresters, 1),
            UnitCard::new(Unit::Herbalists, 1),
        ],
        ..Ruins::default()
    }
    .events();
    conquered_this_turn(&mut events);
    let mut state = events.iter().fold(GameState::default(), apply);
    let mut rngs = GameRngs::resume(0, &sandbox_setup().2);
    let mut play = |state: &mut GameState, action: Action| {
        let produced = decide(state, SOLO, &action, &mut rngs)
            .unwrap_or_else(|error| panic!("{action:?} doit être légale : {error:?}"));
        *state = produced.iter().fold(state.clone(), apply);
        events.extend(produced);
    };
    play(&mut state, sideways(card(March, 1)));
    let end_turn = legal_actions(&state, SOLO)
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { .. }))
        .expect("finir le tour est légal");
    play(&mut state, end_turn);
    (events, rngs.positions())
}

/// Première reconnaissance jouée jusqu'au bout depuis `cite-en-vue` (issue privée 98) : Marche, explorer
/// (1, 1) révèle la cité, fin du tour, Endurance au dernier tour puis fin de partie (spec 063).
fn finished_reconnaissance() -> Vec<Event> {
    let mut events = city_in_view();
    let mut state = events.iter().fold(GameState::default(), apply);
    let mut play = |state: &mut GameState, action: Action| {
        let produced = events_of(state, &action);
        *state = produced.iter().fold(state.clone(), apply);
        events.extend(produced);
    };
    let end_turn = |state: &GameState| {
        legal_actions(state, SOLO)
            .into_iter()
            .find(|action| matches!(action, Action::EndTurn { .. }))
            .expect("finir le tour est légal")
    };
    play(&mut state, basic(card(March, 1)));
    play(
        &mut state,
        Action::Explore {
            position: TilePosition::from_lattice(1, 1),
        },
    );
    let action = end_turn(&state);
    play(&mut state, action);
    play(&mut state, basic(card(Stamina, 1)));
    let action = end_turn(&state);
    play(&mut state, action);
    events
}

/// Première reconnaissance, la tuile de cité (royaume 5) prochaine de la pioche ; au village,
/// deux Marche pour explorer l'emplacement (1, 1).
fn city_in_view() -> Vec<Event> {
    Sandbox {
        scenario: Scenario::first_reconnaissance().without_dummy(),
        figure: Some(VILLAGE),
        hand: vec![
            card(March, 1),
            card(March, 2),
            card(Stamina, 1),
            card(Rage, 1),
            card(Promise, 1),
        ],
        next: vec![TileId::Core(5), TileId::Countryside(3), TileId::Core(2)],
        ..Sandbox::default()
    }
    .events()
}

/// La graine de `cites-au-hasard`, qui tire la cité rouge.
const RANDOM_CITY_SEED: u64 = 3;

/// Spec #438 : Conquête en solitaire, niveaux +2 et cités aléatoires, la tuile royaume 6 (cité bleue
/// imprimée) prochaine de la pioche ; au village, une Marche pour explorer l'emplacement (1, 1).
fn random_city_in_view() -> Vec<Event> {
    let events = Sandbox {
        scenario: Scenario::solo_conquest()
            .without_dummy()
            .with_city_level_change(2)
            .with_random_cities(),
        figure: Some(VILLAGE),
        hand: conquest_hand(),
        next: vec![TileId::Core(6), TileId::Countryside(3), TileId::Core(5)],
        ..Sandbox::default()
    }
    .events();
    with_seed(events, RANDOM_CITY_SEED)
}

/// Spec #502 : bac à sable, Mégapole de niveau 9, la tuile royaume 5 (cité verte) prochaine de la
/// pioche ; sur la clairière de la campagne 2, de quoi explorer l'emplacement (1, 1) puis s'approcher par
/// le marais, sans provoquer les orques de la tuile.
fn megapolis_in_view() -> Vec<Event> {
    let mut events = Sandbox {
        scenario: sandbox_megapolis(9),
        figure: Some(NEXT_TO_SWAMP),
        hand: conquest_hand(),
        next: vec![TileId::Core(5), TileId::Countryside(3), TileId::Core(2)],
        ..Sandbox::default()
    }
    .events();
    events.extend(crystals(&[BasicColor::Blue]));
    turn_start(events)
}

/// La clairière de la campagne 2, et le marais de la tuile royaume 5, voisin des deux moitiés.
const NEXT_TO_SWAMP: Hex = Hex::new(4, -3);
const SWAMP: Hex = Hex::new(4, -4);

/// Spec #502 : Mégapole rouge et blanche de niveau 22, ses dix défenseurs retournés, la figurine
/// voisine des deux moitiés. Le rouge rend brutal et le blanc ajoute une armure : deux bonus à lire.
fn megapolis_assault() -> Vec<Event> {
    use arcanum_core::Enemy::*;
    let mut events = City {
        scenario: sandbox_megapolis(22),
        tile: TileId::Core(8),
        figure: NEAR_BOTH,
        hand: conquest_hand(),
        level: 11,
        defenders: [Gargoyle, Monks, AltemGuardsmen, Gunners, Freezers]
            .map(|enemy| token(enemy, 1))
            .to_vec(),
        right: Some(RightHalf {
            color: BasicColor::White,
            level: 11,
            defenders: vec![
                token(Swordsmen, 1),
                token(AltemGuardsmen, 2),
                token(Gunners, 2),
                token(Freezers, 2),
                token(AltemMages, 1),
            ],
        }),
        face_up: true,
        ..City::default()
    }
    .events();
    events.extend(crystals(&[BasicColor::Blue, BasicColor::Red]));
    turn_start(events)
}

/// Spec #502 : Mégapole bleue et blanche conquise (4 Boucliers, le joueur Seigneur), la figurine dans la
/// moitié gauche ; les offres et la main de `conquered_city`, un cristal par couleur d'un sort de l'offre.
fn megapolis_taken() -> Vec<Event> {
    let mut events = conquered_megapolis(
        TileId::Core(6),
        BasicColor::White,
        CITY,
        conquered_city_hand(),
    );
    let conquest = events.pop().expect("la conquête");
    events.extend([gargoyle(), minotaur(), guardsmen(), monks()].map(city_shield));
    events.push(conquest);
    events.extend(conquered_city_offers());
    events.extend(crystals(&BasicColor::ALL));
    turn_start(events)
}

/// Spec 051 : Tovak dans Première reconnaissance, sur le village voisin des Rôdeurs, niveau 3 avec
/// 15 de gloire (niveau 4 à la fin du tour) ; Bretteur de glace, Motivation (retournée) et Magie
/// inutile gagnées, les sept autres compétences de Tovak dans la pile ; les offres de la vraie mise
/// en place. Finir le tour ouvre la fenêtre du choix de compétence.
fn skills() -> Vec<Event> {
    use arcanum_core::{Effect, Skill};
    let owned = [
        Skill::ColdSwordsmanship,
        Skill::MotivationTovak,
        Skill::WhoNeedsMagic,
    ];
    let mut events = Sandbox {
        scenario: Scenario::first_reconnaissance().without_dummy(),
        hero: arcanum_core::Hero::Tovak,
        figure: Some(VILLAGE),
        hand: vec![
            card(March, 1),
            card(March, 2),
            card(Rage, 1),
            card(Swiftness, 1),
            card(Stamina, 1),
        ],
        placed: vec![(prowlers(), ORCS_2)],
        ..Sandbox::default()
    }
    .events();
    // Les niveaux d'abord : sans pile ni offre, le niveau 2 n'attend ni compétence ni carte.
    events.extend(settled_progress(15, 3));
    events.extend(sandbox_offers());
    events.push(Event::SkillPileShuffled {
        player: SOLO,
        order: Skill::ALL
            .into_iter()
            .filter(|skill| solo_skill(*skill, arcanum_core::Hero::Tovak) && !owned.contains(skill))
            .collect(),
    });
    events.extend(owned.map(|skill| Event::SkillGained {
        player: SOLO,
        skill,
    }));
    events.push(Event::SkillUsed {
        player: SOLO,
        skill: Skill::MotivationTovak,
        option: 0,
        effect: Effect::DrawAndToken {
            cards: 2,
            token: BasicColor::Blue,
        },
    });
    events
}

/// Spec 058 : `hero` sur le village, voisin de `enemy` (orques ②), la main `hand`, les compétences `owned`
/// gagnées, au niveau `level`, les cristaux `crystals` ; les offres de la vraie mise en place.
fn second_batch(
    hero: arcanum_core::Hero,
    hand: Vec<CardId>,
    owned: &[arcanum_core::Skill],
    level: u8,
    crystals: &[BasicColor],
    enemy: EnemyToken,
) -> Vec<Event> {
    let mut events = Sandbox {
        hero,
        figure: Some(VILLAGE),
        hand,
        placed: vec![(enemy, ORCS_2)],
        ..Sandbox::default()
    }
    .events();
    events.extend(settled_progress(0, level));
    events.extend(sandbox_offers());
    events.extend(owned.iter().map(|&skill| Event::SkillGained {
        player: SOLO,
        skill,
    }));
    events.extend(crystals.iter().map(|&color| Event::CrystalGained {
        player: SOLO,
        color,
    }));
    events
}

/// Spec 060 : Première reconnaissance, Tovak sur le village, `hand` en main ; le choix de la
/// tactique de `time` attend.
fn tactics_decor(time: arcanum_core::TimeOfDay, hand: Vec<CardId>) -> Vec<Event> {
    Sandbox {
        scenario: Scenario::first_reconnaissance().without_dummy(),
        hero: arcanum_core::Hero::Tovak,
        figure: Some(VILLAGE),
        hand,
        time,
        tactic_pending: true,
        ..Sandbox::default()
    }
    .events()
}

fn tactics_hand() -> Vec<CardId> {
    vec![
        card(March, 1),
        card(March, 2),
        card(Stamina, 1),
        card(Rage, 1),
        card(Promise, 1),
    ]
}

/// Les événements `events`, puis ceux des `actions` jouées dans l'ordre.
fn then_played(mut events: Vec<Event>, actions: &[Action]) -> Vec<Event> {
    for action in actions {
        let state = events.iter().fold(GameState::default(), apply);
        events.extend(events_of(&state, action));
    }
    events
}

/// Spec 060 : manche 3 (Jour), Planification et Préparation retirées aux manches d'avant ; le
/// choix de la tactique attend.
fn tactics_third_round() -> Vec<Event> {
    let mut events = tactics_decor(arcanum_core::TimeOfDay::Day, tactics_hand());
    let at = events
        .iter()
        .position(|event| matches!(event, Event::HeroFigurePlaced { .. }))
        .expect("la figurine posée");
    events.splice(
        at..at,
        [
            Event::RoundStarted {
                round: 3,
                time_of_day: arcanum_core::TimeOfDay::Day,
            },
            Event::TacticsRemoved {
                tactics: vec![
                    arcanum_core::Tactic::Planning,
                    arcanum_core::Tactic::Preparation,
                ],
            },
        ],
    );
    events
}

/// Spec 060 : la manche 3 de `tactics_third_round`, Vol de mana pris et le dé bleu posé dessus.
fn tactics_stolen_die() -> Vec<Event> {
    then_played(
        tactics_third_round(),
        &[
            Action::ChooseTactic {
                tactic: arcanum_core::Tactic::ManaSteal,
            },
            Action::StealDie { die: 2 },
        ],
    )
}

/// Spec 060 : manche 2 (Nuit), Provisions prise, deux cartes posées dessous (tours 1 et 2).
fn tactics_night() -> Vec<Event> {
    let mut events = then_played(
        tactics_decor(arcanum_core::TimeOfDay::Night, tactics_hand()),
        &[
            Action::ChooseTactic {
                tactic: arcanum_core::Tactic::SparingPower,
            },
            Action::SparingPower { take: false },
        ],
    );
    events.push(Event::TurnStarted {
        player: SOLO,
        turn: 2,
    });
    then_played(events, &[Action::SparingPower { take: false }])
}

/// Spec 060, Q5 : Longue Nuit prise, deck de 2 cartes, une carte dans la défausse ; Marche jouée
/// de côté et le tour fini en défaussant 3 cartes : la pioche s'arrête sur la fenêtre de Longue
/// Nuit.
fn tactics_long_night() -> Vec<Event> {
    let deck = [card(Swiftness, 1), card(Swiftness, 2)];
    let mut drawn = tactics_hand();
    drawn.push(card(Threaten, 1));
    let mut events = tactics_decor(arcanum_core::TimeOfDay::Night, drawn.clone());
    let mut order = drawn;
    order.extend(deck);
    let at = events
        .iter()
        .position(|event| matches!(event, Event::DeckShuffled { .. }))
        .expect("le deck mélangé");
    events[at] = Event::DeckShuffled {
        player: SOLO,
        order,
    };
    events.push(Event::CardDiscarded {
        player: SOLO,
        card: card(Threaten, 1),
    });
    let events = then_played(
        events,
        &[
            Action::ChooseTactic {
                tactic: arcanum_core::Tactic::LongNight,
            },
            sideways(card(March, 1)),
        ],
    );
    let state = events.iter().fold(GameState::default(), apply);
    let end = legal_actions(&state, SOLO)
        .into_iter()
        .find(|action| {
            matches!(action, Action::EndTurn { discard, .. }
                if *discard == [card(March, 2), card(Stamina, 1), card(Rage, 1)])
        })
        .expect("la fin du tour qui défausse 3 cartes");
    then_played(events, &[end])
}

/// Spec 061 : le deck de départ de `hero` pour le fantôme (exemplaires n° 101 et plus), dans l'ordre
/// du contenu.
fn dummy_deck(hero: arcanum_core::Hero) -> Vec<CardId> {
    hero.starting_deck()
        .into_iter()
        .map(|card| CardId::new(card.card(), card.copy() + arcanum_core::DUMMY_COPY_OFFSET))
        .collect()
}

/// Spec 061 : Première reconnaissance avec fantôme Goldyx (cristaux vert, vert, bleu), Tovak sur le
/// village, la main des tactiques ; les offres de la vraie mise en place ; le choix de la
/// tactique de jour attend.
fn dummy_decor() -> Vec<Event> {
    let mut events = Sandbox {
        scenario: Scenario::first_reconnaissance(),
        hero: arcanum_core::Hero::Tovak,
        figure: Some(VILLAGE),
        hand: tactics_hand(),
        tactic_pending: true,
        ..Sandbox::default()
    }
    .events();
    events.extend(sandbox_offers());
    events.push(dummy_set_up());
    events
}

fn dummy_set_up() -> Event {
    use arcanum_core::Skill;
    Event::DummySetUp {
        hero: arcanum_core::Hero::Goldyx,
        crystals: vec![BasicColor::Green, BasicColor::Green, BasicColor::Blue],
        skills: Skill::ALL
            .into_iter()
            .filter(|skill| solo_skill(*skill, arcanum_core::Hero::Goldyx))
            .collect(),
        deck: dummy_deck(arcanum_core::Hero::Goldyx),
    }
}

/// Spec 061 : `dummy_decor`, le fantôme a déjà retourné 14 cartes (4 tours de 3, puis 2) ; le
/// joueur prend Lève-tôt et joue en premier : deck du fantôme à 2 cartes, début du tour 1.
fn dummy_announcing() -> Vec<Event> {
    let mut events = dummy_decor();
    let deck = dummy_deck(arcanum_core::Hero::Goldyx);
    events.extend(
        [0..3, 3..6, 6..9, 9..12, 12..14].map(|range| Event::DummyTurnPlayed {
            cards: deck[range].to_vec(),
        }),
    );
    then_played(
        events,
        &[Action::ChooseTactic {
            tactic: arcanum_core::Tactic::EarlyBird,
        }],
    )
}

/// Spec #369 : `dummy_announcing` jouée jusqu'à la manche 2 (Nuit), Provisions prise, une carte
/// posée dessous avant chaque tour ; s'arrête sur la fenêtre de Provisions du dernier tour, le
/// fantôme ayant annoncé la fin de la manche.
fn sparing_power_last_turn() -> Vec<Event> {
    use arcanum_core::Tactic;
    let mut events = dummy_announcing();
    loop {
        let state = events.iter().fold(GameState::default(), apply);
        let legal = legal_actions(&state, SOLO);
        let first = |wanted: fn(&Action) -> bool| legal.iter().find(|&action| wanted(action));
        let store = first(|action| matches!(action, Action::SparingPower { take: false }));
        if store.is_some()
            && view(&state, SOLO)
                .dummy
                .is_some_and(|dummy| dummy.announced)
        {
            return events;
        }
        // Une carte jouée de côté par tour, la fin du tour dès qu'elle est permise.
        let action = store
            .or(first(|action| {
                matches!(
                    action,
                    Action::ChooseTactic {
                        tactic: Tactic::SparingPower
                    }
                )
            }))
            .or(
                first(|action| matches!(action, Action::EndTurn { .. })).filter(|_| {
                    !view(&state, SOLO).play_area.is_empty() || view(&state, SOLO).hand.is_empty()
                }),
            )
            .cloned()
            .unwrap_or_else(|| {
                let hand = state.hand(SOLO);
                sideways(*hand.first().expect("une carte à jouer"))
            });
        events = then_played(events, &[action]);
    }
}

/// Spec #21 : `dummy_decor`, le deck du fantôme posé pour un tour visible : il a déjà retourné
/// Détermination, Menace, Tranquillité (Goldyx n'a pas Concentration) ; son deck commence par Rage,
/// Célérité, Marche (verte : 2 de plus pour ses 2 cristaux verts), Endurance, Promesse. Le joueur
/// prend Lève-tôt et joue en premier, début du tour 1.
fn dummy_tempo() -> Vec<Event> {
    let mut deck = dummy_deck(arcanum_core::Hero::Goldyx);
    let order = [
        Determination,
        Threaten,
        Tranquility,
        Rage,
        Swiftness,
        March,
        Stamina,
        Promise,
    ];
    for (place, action) in order.into_iter().enumerate() {
        let found = deck[place..]
            .iter()
            .position(|card| card.card() == arcanum_core::DeedCard::Basic(action))
            .expect("carte du deck de départ");
        deck.swap(place, place + found);
    }
    let mut events = dummy_decor();
    for event in &mut events {
        if let Event::DummySetUp { deck: set_up, .. } = event {
            set_up.clone_from(&deck);
        }
    }
    events.push(Event::DummyTurnPlayed {
        cards: deck[..3].to_vec(),
    });
    then_played(
        events,
        &[Action::ChooseTactic {
            tactic: arcanum_core::Tactic::EarlyBird,
        }],
    )
}

/// Un tour de remplissage : la première carte jouée de côté, puis la première fin de tour.
fn filler_turn(state: &GameState) -> GameState {
    let card = state
        .hand(SOLO)
        .iter()
        .copied()
        .find(|card| !card.card().is_wound())
        .expect("une carte à jouer");
    let state = done(state, sideways(card));
    let end = legal_actions(&state, SOLO)
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { .. }))
        .expect("finir le tour est légal");
    done(&state, end)
}

/// Spec 061 : `dummy_decor` au niveau 1 avec 1 gloire, la pile de compétences de Tovak mélangée,
/// Lève-tôt prise ; les Rôdeurs à côté : les vaincre (+2) mène au niveau 2 à la fin du tour.
fn dummy_skill() -> Vec<Event> {
    use arcanum_core::Skill;
    let mut events = Sandbox {
        scenario: Scenario::first_reconnaissance(),
        hero: arcanum_core::Hero::Tovak,
        figure: Some(VILLAGE),
        hand: vec![
            card(Swiftness, 1),
            card(March, 1),
            card(Rage, 1),
            card(Promise, 1),
            card(Stamina, 1),
        ],
        placed: vec![(prowlers(), ORCS_2)],
        tactic_pending: true,
        ..Sandbox::default()
    }
    .events();
    events.extend(settled_progress(1, 1));
    events.extend(sandbox_offers());
    events.push(Event::SkillPileShuffled {
        player: SOLO,
        order: Skill::ALL
            .into_iter()
            .filter(|skill| solo_skill(*skill, arcanum_core::Hero::Tovak))
            .collect(),
    });
    events.push(dummy_set_up());
    then_played(
        events,
        &[Action::ChooseTactic {
            tactic: arcanum_core::Tactic::EarlyBird,
        }],
    )
}

/// Issue #378 : `dummy_skill`, le fantôme a annoncé la fin de la manche, les Rôdeurs défiés.
fn last_turn_combat() -> Vec<Event> {
    let mut events = dummy_skill();
    events.push(Event::DummyAnnouncedEndOfRound);
    then_played(
        events,
        &[Action::Challenge { enemy: ORCS_2 }, Action::StartCombat],
    )
}

/// Issue #92 : `dummy_skill` jouée jusqu'à la fenêtre du niveau 2 (spec #20) : une compétence de
/// Goldyx déjà dans l'offre commune, les Rôdeurs vaincus (+2 gloire), Célérité jouée de côté et
/// fin du tour lancée.
fn even_level_choice() -> Vec<Event> {
    let mut events = dummy_skill();
    events.push(Event::SkillToCommonOffer {
        skill: arcanum_core::Skill::ALL
            .into_iter()
            .find(|skill| skill.hero() == arcanum_core::Hero::Goldyx)
            .expect("une compétence de Goldyx"),
    });
    events.push(Event::EnemiesDefeated {
        player: SOLO,
        enemies: vec![prowlers()],
        fame: 2,
    });
    let events = then_played(events, &[sideways(card(Swiftness, 1))]);
    let state = events.iter().fold(GameState::default(), apply);
    let end_turn = legal_actions(&state, SOLO)
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { .. }))
        .expect("finir le tour est légal");
    then_played(events, &[end_turn])
}

// --- Conquête en solitaire (spec 064) ---

/// La main des parties de Conquête en solitaire : Marche, Détermination, Rage, Célérité, Endurance.
fn conquest_hand() -> Vec<CardId> {
    vec![
        card(March, 1),
        card(Determination, 1),
        card(Rage, 1),
        card(Swiftness, 1),
        card(Stamina, 1),
    ]
}

/// Spec 064 : les tuiles de campagne 3 à 7 posées en (1, 1), (0, 2), (1, 2), (0, 3) et (1, 3) ;
/// la prochaine est la tuile royaume 2. Figurine sur la colline E de (1, 1), (5, −5) : elle touche
/// (2, 0), sur la côte (refusée à la tuile royaume), et (2, 1), à l'intérieur (permise).
fn conquest_coast() -> Vec<Event> {
    let mut next: Vec<TileId> = (3..=7).map(TileId::Countryside).collect();
    next.extend([2, 6, 3, 7].map(TileId::Core));
    let mut events = Sandbox {
        scenario: Scenario::solo_conquest().without_dummy(),
        figure: Some(Hex::new(5, -5)),
        hand: conquest_hand(),
        next,
        ..Sandbox::default()
    }
    .events();
    events.extend(
        [(1, 1), (0, 2), (1, 2), (0, 3), (1, 3)]
            .into_iter()
            .zip(3..)
            .map(|((i, j), tile)| Event::TileRevealed {
                tile: TileId::Countryside(tile),
                position: TilePosition::from_lattice(i, j),
            }),
    );
    turn_start(events)
}

/// La cité bleue (royaume 6) posée en (2, 1) et conquise, 3 Boucliers du joueur : la première.
fn first_city_conquered() -> Vec<Event> {
    let hex = Hex::new(7, -7);
    let mut events = vec![
        Event::TileRevealed {
            tile: TileId::Core(6),
            position: TilePosition::from_lattice(2, 1),
        },
        Event::CityPlaced {
            hex,
            color: BasicColor::Blue,
            level: 5,
        },
    ];
    events.extend((0..3).map(|_| Event::CityShieldPlaced {
        player: SOLO,
        hex,
        enemy: guardsmen(),
    }));
    events.push(Event::CityConquered { hex, leader: SOLO });
    events
}

/// La manche `round` de `events` : la manche 1 de jour (ou 2 de nuit) de l'arène devient `round`.
fn at_round(
    mut events: Vec<Event>,
    round: u32,
    time_of_day: arcanum_core::TimeOfDay,
) -> Vec<Event> {
    events.retain(|event| !matches!(event, Event::RoundStarted { .. }));
    // Juste après les deux tuiles de la mise en place, comme la manche de nuit de l'arène.
    events.insert(5, Event::RoundStarted { round, time_of_day });
    events
}

/// Le choix de la tactique en attente : la tactique posée par l'arène retirée, le fantôme mis en
/// place, puis le joueur prend `tactic` (le fantôme tire la sienne).
fn with_dummy_tactic(mut events: Vec<Event>, tactic: arcanum_core::Tactic) -> Vec<Event> {
    events.retain(|event| !matches!(event, Event::TacticChosen { .. }));
    events.push(dummy_set_up());
    then_played(events, &[Action::ChooseTactic { tactic }])
}

/// Spec 064 : manche 3 de jour ; la cité bleue conquise ; la cité rouge niveau 8 (royaume 8) en
/// A + B, défendue par le seul Minotaure, face visible, 3 Boucliers du joueur dessus ; figurine
/// voisine (3, −4) ; cristaux bleu et rouge ; fantôme Goldyx.
fn conquest_last_city() -> Vec<Event> {
    let mut events: Vec<Event> = City {
        scenario: Scenario::solo_conquest(),
        tile: TileId::Core(8),
        figure: NEAR_CITY,
        hand: conquest_hand(),
        defenders: vec![token(arcanum_core::Enemy::Minotaur, 1)],
        face_up: true,
        ..City::default()
    }
    .events()
    .into_iter()
    .map(|event| match event {
        Event::CityPlaced { hex, color, .. } => Event::CityPlaced {
            hex,
            color,
            level: 8,
        },
        other => other,
    })
    .collect();
    events.extend(first_city_conquered());
    events.extend((0..3).map(|_| Event::CityShieldPlaced {
        player: SOLO,
        hex: CITY,
        enemy: guardsmen(),
    }));
    events.extend(crystals(&[BasicColor::Blue, BasicColor::Red]));
    let events = at_round(events, 3, arcanum_core::TimeOfDay::Day);
    with_dummy_tactic(events, arcanum_core::Tactic::EarlyBird)
}

/// `conquete-derniere-cite` jouée jusqu'au bout : Marche, assaut, le Minotaure vaincu (posé en
/// phase d'attaque : le combat se vérifie à l'œil depuis `conquete-derniere-cite`), fin du combat,
/// fin du tour, puis le dernier tour (Célérité de côté) et sa fin.
fn conquest_won() -> Vec<Event> {
    let mut events = conquest_last_city();
    let mut state = events.iter().fold(GameState::default(), apply);
    let play = |state: &mut GameState, events: &mut Vec<Event>, action: Action| {
        let produced = events_of(state, &action);
        *state = produced.iter().fold(state.clone(), apply);
        events.extend(produced);
    };
    let end_turn = |state: &GameState| {
        legal_actions(state, SOLO)
            .into_iter()
            .find(|action| matches!(action, Action::EndTurn { .. }))
            .expect("finir le tour est légal")
    };
    play(&mut state, &mut events, basic(card(March, 1)));
    play(&mut state, &mut events, Action::MoveHero { to: CITY });
    play(&mut state, &mut events, Action::StartCombat);
    let minotaur = token(arcanum_core::Enemy::Minotaur, 1);
    let posed = [
        Event::CombatPhaseStarted {
            player: SOLO,
            phase: arcanum_core::CombatPhase::Attack,
        },
        Event::EnemiesDefeated {
            player: SOLO,
            enemies: vec![minotaur],
            fame: u32::from(minotaur.enemy().definition().fame),
        },
    ];
    for event in posed {
        state = apply(state, &event);
        events.push(event);
    }
    play(&mut state, &mut events, Action::EndCombat);
    let action = end_turn(&state);
    play(&mut state, &mut events, action);
    play(&mut state, &mut events, sideways(card(Swiftness, 1)));
    let action = end_turn(&state);
    play(&mut state, &mut events, action);
    events
}

/// Spec 064 : nuit, manche 6 ; la cité bleue conquise ; le fantôme a retourné tout son deck et
/// annoncé la fin de la manche : ce tour est le dernier du joueur.
fn conquest_failed() -> Vec<Event> {
    let mut events = Sandbox {
        scenario: Scenario::solo_conquest(),
        figure: Some(VILLAGE),
        hand: conquest_hand(),
        time: arcanum_core::TimeOfDay::Night,
        ..Sandbox::default()
    }
    .events();
    events.extend(first_city_conquered());
    let events = at_round(events, 6, arcanum_core::TimeOfDay::Night);
    let mut events = with_dummy_tactic(events, arcanum_core::Tactic::FromTheDusk);
    let deck = dummy_deck(arcanum_core::Hero::Goldyx);
    events.extend(deck.chunks(3).map(|cards| Event::DummyTurnPlayed {
        cards: cards.to_vec(),
    }));
    events.push(Event::DummyAnnouncedEndOfRound);
    events
}

/// La plaine N-E de la tuile de la cité blanche, voisine de la cité.
const VITRINE_FIGURE: Hex = Hex::new(5, -6);

/// Spec #112 : vitrine de la page web. Conquête en solitaire, Arythea niveau 7 (50 de gloire), trois
/// compétences, trois unités et trois cristaux ; la cité blanche (royaume 7) en A + B, défenses face
/// cachée, et trois tuiles de campagne autour (3 en 2A, 4 en 2B, 5 en 2A + B) ; figurine voisine de
/// la cité, au début du tour ; la forteresse, les terres de reproduction et le lac S-E de la tuile de
/// cité gardés (Gardes, Minotaure, dragon de feu).
fn vitrine_plateau() -> Vec<Event> {
    use arcanum_core::Skill;
    let owned = [Skill::DarkPaths, Skill::BurningPower, Skill::Invocation];
    let mut events = City {
        scenario: Scenario::solo_conquest().without_dummy(),
        tile: TileId::Core(7),
        figure: VITRINE_FIGURE,
        hand: conquest_hand(),
        placed: vec![
            (guardsmen(), Hex::new(3, -5)),
            (token(arcanum_core::Enemy::Minotaur, 1), Hex::new(4, -6)),
            (token(arcanum_core::Enemy::FireDragon, 1), Hex::new(4, -4)),
        ],
        ..City::default()
    }
    .events();
    events.extend(
        [(3, (2, 0)), (4, (0, 2)), (5, (2, 1))].map(|(tile, (i, j))| Event::TileRevealed {
            tile: TileId::Countryside(tile),
            position: TilePosition::from_lattice(i, j),
        }),
    );
    events.extend(settled_progress(50, 7));
    events.extend(city_offers(
        &[
            UnitCard::new(Unit::UtemSwordsmen, 1),
            UnitCard::new(Unit::FireMages, 1),
            UnitCard::new(Unit::GuardianGolems, 1),
        ],
        &[UnitCard::new(Unit::Herbalists, 1)],
    ));
    events.push(Event::SkillPileShuffled {
        player: SOLO,
        order: Skill::ALL
            .into_iter()
            .filter(|skill| {
                solo_skill(*skill, arcanum_core::Hero::Arythea) && !owned.contains(skill)
            })
            .collect(),
    });
    events.extend(owned.map(|skill| Event::SkillGained {
        player: SOLO,
        skill,
    }));
    events.extend(crystals(&[
        BasicColor::Red,
        BasicColor::Red,
        BasicColor::White,
    ]));
    turn_start(events)
}

/// Spec #192 : Première reconnaissance à plusieurs, graine 7, juste après la mise en place ; les
/// générateurs suivent, pour jouer la suite.
fn shared_screen(names: &[&str], heroes: &[arcanum_core::Hero]) -> (Vec<Event>, GameRngs) {
    shared_setup(Scenario::first_reconnaissance(), names, heroes)
}

/// La mise en place de `scenario` à plusieurs, graine 7 ; les générateurs suivent.
fn shared_setup(
    scenario: Scenario,
    names: &[&str],
    heroes: &[arcanum_core::Hero],
) -> (Vec<Event>, GameRngs) {
    let config = GameConfig {
        heroes: heroes.to_vec(),
        player_names: names.iter().map(|name| name.to_string()).collect(),
        seats: Vec::new(),
        ..GameConfig::solo(7, scenario, heroes[0])
    };
    let mut rngs = config.rngs();
    let events = new_game(&config, &mut rngs);
    (events, rngs)
}

/// Le joueur qui décide joue la première action légale que `wanted` retient.
fn shared_play(events: &mut Vec<Event>, rngs: &mut GameRngs, wanted: impl Fn(&Action) -> bool) {
    let state = events.iter().fold(GameState::default(), apply);
    let player = view(&state, PlayerId(0))
        .current_player
        .expect("un joueur décide");
    let action = legal_actions(&state, player)
        .into_iter()
        .find(|action| wanted(action))
        .unwrap_or_else(|| panic!("aucune action voulue pour {player:?}"));
    events.extend(decide(&state, player, &action, rngs).expect("action légale"));
}

fn shared_tactic(events: &mut Vec<Event>, rngs: &mut GameRngs, tactic: arcanum_core::Tactic) {
    shared_play(events, rngs, |action| {
        *action == Action::ChooseTactic { tactic }
    });
}

const LEA: PlayerId = PlayerId(0);
const SAM: PlayerId = PlayerId(1);
const ZOE: PlayerId = PlayerId(2);

/// Spec #192 : Léa (Arythea), Sam (Tovak), Max (Goldyx).
fn three_players() -> (Vec<Event>, GameRngs) {
    use arcanum_core::Hero::*;
    shared_screen(&["Léa", "Sam", "Max"], &[Arythea, Tovak, Goldyx])
}

/// Spec #192 : Max prend Départ flamboyant (5), Sam Planification (4), Léa Lève-tôt (1) ; Léa
/// avance d'une case et finit son tour ; un Bouclier de Léa sur le village (2, −3), pour son
/// drapeau. Le tour de Sam attend derrière son bandeau.
fn shared_screen_turn() -> (Vec<Event>, RngPositions) {
    use arcanum_core::Tactic::*;
    let (mut events, mut rngs) = three_players();
    for tactic in [GreatStart, Planning, EarlyBird] {
        shared_tactic(&mut events, &mut rngs, tactic);
    }
    for _ in 0..4 {
        let state = events.iter().fold(GameState::default(), apply);
        let moves = legal_actions(&state, LEA)
            .into_iter()
            .any(|action| matches!(action, Action::MoveHero { .. }));
        if moves {
            break;
        }
        shared_play(&mut events, &mut rngs, |action| {
            matches!(
                action,
                Action::PlayCard {
                    play: arcanum_core::CardPlay::Sideways(arcanum_core::SidewaysEffect::Move),
                    ..
                }
            )
        });
    }
    shared_play(&mut events, &mut rngs, |action| {
        matches!(action, Action::MoveHero { .. })
    });
    events.push(Event::SiteConquered {
        player: LEA,
        hex: Hex::new(2, -3),
    });
    shared_play(&mut events, &mut rngs, |action| {
        matches!(action, Action::EndTurn { .. })
    });
    (events, rngs.positions())
}

/// Spec #192 : Léa (Arythea) et Sam (Tovak), 3e et dernière manche à deux (Jour) ; Sam prend
/// Planification (4), Léa Lève-tôt (1) ; le deck de Léa vidé, elle annonce la fin de la manche : dernier tour de
/// Sam, dont la fin termine la partie.
fn shared_screen_end() -> (Vec<Event>, RngPositions) {
    use arcanum_core::Hero::*;
    use arcanum_core::Tactic::*;
    let (mut events, mut rngs) = shared_screen(&["Léa", "Sam"], &[Arythea, Tovak]);
    // Comme `tactics_third_round` : la manche posée avant la figurine.
    let at = events
        .iter()
        .position(|event| matches!(event, Event::HeroFigurePlaced { .. }))
        .expect("la figurine posée");
    events.insert(
        at,
        Event::RoundStarted {
            round: 3,
            time_of_day: arcanum_core::TimeOfDay::Day,
        },
    );
    shared_tactic(&mut events, &mut rngs, Planning);
    shared_tactic(&mut events, &mut rngs, EarlyBird);
    let state = events.iter().fold(GameState::default(), apply);
    for &card in state.deck(LEA) {
        events.push(Event::CardDrawn { player: LEA, card });
    }
    shared_play(&mut events, &mut rngs, |action| {
        *action == Action::AnnounceEndOfRound
    });
    (events, rngs.positions())
}

/// Spec #193 : Conquête éclair à 4, Léa (Arythea), Sam (Tovak), Max (Goldyx), Zoé (Norowas).
fn blitz_four() -> (Vec<Event>, GameRngs) {
    use arcanum_core::Hero::*;
    shared_setup(
        Scenario::blitz_conquest(),
        &["Léa", "Sam", "Max", "Zoé"],
        &[Arythea, Tovak, Goldyx, Norowas],
    )
}

/// La main de `player` devient `hand` : en tête de son deck mélangé, puis tirée.
fn with_hand(events: &mut [Event], player: PlayerId, hand: &[CardId]) {
    let mut drawn = hand.iter();
    for event in events.iter_mut() {
        match event {
            Event::DeckShuffled { player: p, order } if *p == player => {
                let rest: Vec<CardId> = order
                    .iter()
                    .copied()
                    .filter(|card| !hand.contains(card))
                    .collect();
                *order = hand.iter().copied().chain(rest).collect();
            }
            Event::CardDrawn { player: p, card } if *p == player => {
                if let Some(&next) = drawn.next() {
                    *card = next;
                }
            }
            _ => {}
        }
    }
}

/// La manche `round` posée avant les figurines, comme `shared_screen_end`.
fn shared_at_round(events: &mut Vec<Event>, round: u32, time_of_day: arcanum_core::TimeOfDay) {
    let at = events
        .iter()
        .position(|event| matches!(event, Event::HeroFigurePlaced { .. }))
        .expect("la figurine posée");
    events.insert(at, Event::RoundStarted { round, time_of_day });
}

/// La cité de `tile` révélée en `position`, de niveau `level`, sur `hex`.
fn shared_city(tile: TileId, position: TilePosition, hex: Hex, level: u8) -> Vec<Event> {
    vec![
        Event::TileRevealed { tile, position },
        Event::CityPlaced {
            hex,
            color: city_color(tile),
            level,
        },
    ]
}

/// Les Boucliers `shields` sur la cité `hex`, dans l'ordre, puis sa conquête par le Seigneur.
fn city_shields(hex: Hex, shields: &[PlayerId], conquered: bool) -> Vec<Event> {
    let mut events: Vec<Event> = shields
        .iter()
        .map(|&player| Event::CityShieldPlaced {
            player,
            hex,
            enemy: guardsmen(),
        })
        .collect();
    if conquered {
        events.push(Event::CityConquered {
            hex,
            leader: arcanum_core::CityState::leader_of(shields).expect("un Bouclier"),
        });
    }
    events
}

/// Chaque joueur prend sa tactique au choix : `first` prend Lève-tôt (1), l'autre Planification
/// (4) ; `first` joue donc le premier.
fn shared_tactics_with_first(events: &mut Vec<Event>, rngs: &mut GameRngs, first: PlayerId) {
    use arcanum_core::Tactic::*;
    for _ in 0..2 {
        let state = events.iter().fold(GameState::default(), apply);
        let picker = view(&state, LEA).current_player.expect("un joueur choisit");
        shared_tactic(
            events,
            rngs,
            if picker == first { EarlyBird } else { Planning },
        );
    }
}

/// Spec #193 : Conquête totale à 2, manche 3 (Jour) ; la cité bleue (royaume 6) en A + B
/// conquise, Seigneur Léa (deux Boucliers), un Bouclier de Sam ; Léa sur la cité, Sam voisin
/// (3, −4) avec deux Marches en main ; Sam joue le premier.
fn shared_city_visit() -> (Vec<Event>, RngPositions) {
    use arcanum_core::Hero::*;
    let (mut events, mut rngs) = shared_setup(
        Scenario::full_conquest(),
        &["Léa", "Sam"],
        &[Arythea, Tovak],
    );
    with_hand(
        &mut events,
        SAM,
        &[
            card(March, 1),
            card(March, 2),
            card(Stamina, 1),
            card(Rage, 1),
            card(Determination, 1),
        ],
    );
    shared_at_round(&mut events, 3, arcanum_core::TimeOfDay::Day);
    events.extend(shared_city(TileId::Core(6), CITY_POSITION, CITY, 4));
    events.extend(city_shields(CITY, &[LEA, LEA, SAM], true));
    events.push(Event::HeroFigurePlaced {
        player: LEA,
        hex: CITY,
    });
    events.push(Event::HeroFigurePlaced {
        player: SAM,
        hex: NEAR_CITY,
    });
    shared_tactics_with_first(&mut events, &mut rngs, SAM);
    (events, rngs.positions())
}

/// La cité verte de la dernière cité de Conquête éclair : (2, 1), à côté de A + B.
const SECOND_CITY_POSITION: TilePosition = TilePosition::from_lattice(2, 1);
const SECOND_CITY: Hex = Hex::new(7, -7);

/// Le Minotaure en tête de la pile brune mélangée, d'où vient un défenseur, posé et révélé sur la
/// dernière cité.
fn last_city_defender(events: &mut Vec<Event>) {
    let minotaur = token(arcanum_core::Enemy::Minotaur, 1);
    for event in events.iter_mut() {
        if let Event::EnemyPileShuffled { color, order } = event
            && *color == minotaur.color()
        {
            order.retain(|token| *token != minotaur);
            order.insert(0, minotaur);
        }
    }
    events.push(Event::DefenderPlaced {
        token: minotaur,
        hex: CITY,
    });
    events.push(Event::EnemyTokenRevealed {
        hex: CITY,
        token: minotaur,
    });
}

/// Spec #193 : Conquête éclair à 2, manche 3 (Jour) ; la cité bleue (royaume 6) en (2, 1)
/// conquise par Sam ; la cité verte niveau 3 (royaume 5) en A + B, défendue par le seul Minotaure,
/// face visible, un Bouclier de Léa dessus ; Léa voisine (3, −4), Gloire 13 et niveau 3, main de
/// `conquete-derniere-cite`, un cristal bleu et un rouge ; Léa joue la première.
fn blitz_last_city() -> (Vec<Event>, RngPositions) {
    use arcanum_core::Hero::*;
    let (mut events, mut rngs) = shared_setup(
        Scenario::blitz_conquest(),
        &["Léa", "Sam"],
        &[Arythea, Tovak],
    );
    with_hand(&mut events, LEA, &conquest_hand());
    shared_at_round(&mut events, 3, arcanum_core::TimeOfDay::Day);
    // Issue privée 296 : gloire et niveau posés avec leur fin de tour, avant les tactiques.
    events.extend(settled_progress(12, 3));
    events.extend(crystals(&[BasicColor::Blue, BasicColor::Red]));
    events.extend(shared_city(
        TileId::Core(6),
        SECOND_CITY_POSITION,
        SECOND_CITY,
        3,
    ));
    events.extend(city_shields(SECOND_CITY, &[SAM], true));
    events.extend(shared_city(TileId::Core(5), CITY_POSITION, CITY, 3));
    last_city_defender(&mut events);
    events.extend(city_shields(CITY, &[LEA], false));
    events.push(Event::HeroFigurePlaced {
        player: LEA,
        hex: NEAR_CITY,
    });
    shared_tactics_with_first(&mut events, &mut rngs, LEA);
    (events, rngs.positions())
}

/// La suite de `conquete-eclair-derniere-cite` : Marche, assaut, le Minotaure vaincu (posé en
/// phase d'attaque), fin du combat ; les événements produits par les actions.
fn blitz_last_city_won() -> (GameState, Vec<Event>) {
    let (events, _) = blitz_last_city();
    let mut state = events.iter().fold(GameState::default(), apply);
    let mut produced = Vec::new();
    let mut play = |state: &mut GameState, action: Action| {
        let new = decide(state, LEA, &action, &mut GameRngs::new(0))
            .unwrap_or_else(|error| panic!("{action:?} doit être légale : {error:?}"));
        *state = new.iter().fold(state.clone(), apply);
        produced.extend(new);
    };
    play(&mut state, basic(card(March, 1)));
    play(&mut state, Action::MoveHero { to: CITY });
    play(&mut state, Action::StartCombat);
    let minotaur = token(arcanum_core::Enemy::Minotaur, 1);
    for event in [
        Event::CombatPhaseStarted {
            player: LEA,
            phase: arcanum_core::CombatPhase::Attack,
        },
        Event::EnemiesDefeated {
            player: LEA,
            enemies: vec![minotaur],
            fame: u32::from(minotaur.enemy().definition().fame),
        },
    ] {
        state = apply(state, &event);
    }
    play(&mut state, Action::EndCombat);
    (state, produced)
}

// --- Spec #198 : coopérations ---

const MAX: PlayerId = PlayerId(2);

/// Spec #198 : la troisième cité de la Coopération totale à 2, posée en (1, 2), libre sur le
/// plateau ouvert de la graine 7.
const THIRD_CITY_POSITION: TilePosition = TilePosition::from_lattice(1, 2);
const THIRD_CITY: Hex = Hex::new(5, -8);

/// Spec #198 : Coopération totale à 3, Léa (Arythea), Sam (Tovak), Max (Goldyx), graine 7 ; le
/// fantôme est Norowas.
fn cooperation_three() -> (Vec<Event>, GameRngs) {
    use arcanum_core::Hero::*;
    shared_setup(
        Scenario::full_cooperation(),
        &["Léa", "Sam", "Max"],
        &[Arythea, Tovak, Goldyx],
    )
}

/// La tactique tirée par le fantôme à la mise en place devient `tactic`.
fn with_dummy_draw(events: &mut [Event], tactic: arcanum_core::Tactic) {
    for event in events.iter_mut() {
        if let Event::DummyTacticDrawn { tactic: drawn } = event {
            *drawn = tactic;
        }
    }
}

/// Le joueur dont c'est le tour joue des cartes de côté jusqu'à pouvoir finir son tour, puis le
/// finit (le tour du fantôme suit, s'il est le suivant).
fn shared_end_turn(events: &mut Vec<Event>, rngs: &mut GameRngs) {
    loop {
        let state = events.iter().fold(GameState::default(), apply);
        let player = view(&state, LEA).current_player.expect("un joueur joue");
        let legal = legal_actions(&state, player);
        if legal
            .iter()
            .any(|action| matches!(action, Action::EndTurn { .. }))
        {
            shared_play(events, rngs, |action| {
                matches!(action, Action::EndTurn { .. })
            });
            return;
        }
        shared_play(events, rngs, |action| {
            matches!(
                action,
                Action::PlayCard {
                    play: arcanum_core::CardPlay::Sideways(_),
                    ..
                } | Action::SparingPower { .. }
                    | Action::DeclineLongNight
            )
        });
    }
}

/// Spec #198 (C8) : le fantôme Planification (4) ; Max Faux départ (2, sans défausser), Sam
/// Départ flamboyant (5), Léa Lève-tôt (1) ; Léa joue son tour : au tour de Max, le fantôme
/// jouera après lui.
fn cooperation_order() -> (Vec<Event>, RngPositions) {
    use arcanum_core::Tactic::*;
    let (mut events, mut rngs) = cooperation_three();
    with_dummy_draw(&mut events, Planning);
    shared_tactic(&mut events, &mut rngs, Rethink);
    shared_play(&mut events, &mut rngs, |action| {
        *action == Action::RethinkDiscard { cards: Vec::new() }
    });
    shared_tactic(&mut events, &mut rngs, GreatStart);
    shared_tactic(&mut events, &mut rngs, EarlyBird);
    shared_end_turn(&mut events, &mut rngs);
    (events, rngs.positions())
}

/// Spec #267 : l'ordre de `cooperation-ordre` (Léa, Max, fantôme, Sam), mais Léa n'a pas
/// joué ; Léa a le Rituel de guérison et deux Blessures, Max Embrasure de la Source et une
/// Blessure, Sam Marche en main.
fn cooperation_skills() -> (Vec<Event>, RngPositions) {
    use arcanum_core::Tactic::*;
    let (mut events, mut rngs) = cooperation_three();
    with_dummy_draw(&mut events, Planning);
    shared_tactic(&mut events, &mut rngs, Rethink);
    shared_play(&mut events, &mut rngs, |action| {
        *action == Action::RethinkDiscard { cards: Vec::new() }
    });
    shared_tactic(&mut events, &mut rngs, GreatStart);
    shared_tactic(&mut events, &mut rngs, EarlyBird);
    with_hand(&mut events, SAM, &[card(March, 1)]);
    for (player, skill, copies) in [
        (LEA, arcanum_core::Skill::RitualOfPain, vec![1, 2]),
        (MAX, arcanum_core::Skill::SourceOpening, vec![3]),
    ] {
        events.push(Event::SkillGained { player, skill });
        events.push(Event::DuelWoundsTaken {
            player,
            wounds: copies.into_iter().map(wound).collect(),
        });
    }
    (events, rngs.positions())
}

/// Spec #198 (C15, C37) : Coopération éclair à 2, Léa (Arythea) et Sam (Tovak) ; Léa Lève-tôt,
/// Sam Planification, le fantôme Départ flamboyant (5, le dernier) ; son deck posé vide, il
/// annonce la fin de la manche à son tour ; Léa joue son dernier tour : celui de Sam attend, et
/// sa fin ouvre le retrait de tactique.
fn cooperation_removal() -> (Vec<Event>, RngPositions) {
    use arcanum_core::Hero::*;
    let (mut events, mut rngs) = shared_setup(
        Scenario::blitz_cooperation(),
        &["Léa", "Sam"],
        &[Arythea, Tovak],
    );
    with_dummy_draw(&mut events, arcanum_core::Tactic::GreatStart);
    shared_tactics_with_first(&mut events, &mut rngs, LEA);
    let state = events.iter().fold(GameState::default(), apply);
    let deck = state.dummy().expect("le fantôme").deck().to_vec();
    events.push(Event::DummyTurnPlayed { cards: deck });
    // Léa, Sam, puis le fantôme annonce ; Léa joue son dernier tour.
    for _ in 0..3 {
        shared_end_turn(&mut events, &mut rngs);
    }
    (events, rngs.positions())
}

/// Spec #198 (C22) : Coopération totale à 2, manche 3 (Jour) ; cités bleue (royaume 6, Sam) et
/// blanche (royaume 7, Léa) conquises ; dernière cité, verte niveau 8 (royaume 5) en A + B
/// (4, −5), défendue par le seul Minotaure, face visible, un Bouclier de Léa ; Léa voisine
/// (3, −4), Lève-tôt, main de `conquete-derniere-cite`, un cristal bleu et un rouge ; Sam
/// Planification, le fantôme Départ flamboyant.
fn cooperation_last_city() -> (Vec<Event>, RngPositions) {
    use arcanum_core::Hero::*;
    let (mut events, mut rngs) = shared_setup(
        Scenario::full_cooperation(),
        &["Léa", "Sam"],
        &[Arythea, Tovak],
    );
    with_hand(&mut events, LEA, &conquest_hand());
    with_dummy_draw(&mut events, arcanum_core::Tactic::GreatStart);
    shared_at_round(&mut events, 3, arcanum_core::TimeOfDay::Day);
    events.extend(settled_progress(12, 3));
    events.extend(crystals(&[BasicColor::Blue, BasicColor::Red]));
    events.extend(shared_city(
        TileId::Core(6),
        SECOND_CITY_POSITION,
        SECOND_CITY,
        5,
    ));
    events.extend(city_shields(SECOND_CITY, &[SAM], true));
    events.extend(shared_city(
        TileId::Core(7),
        THIRD_CITY_POSITION,
        THIRD_CITY,
        5,
    ));
    events.extend(city_shields(THIRD_CITY, &[LEA], true));
    events.extend(shared_city(TileId::Core(5), CITY_POSITION, CITY, 8));
    last_city_defender(&mut events);
    events.extend(city_shields(CITY, &[LEA], false));
    events.push(Event::HeroFigurePlaced {
        player: LEA,
        hex: NEAR_CITY,
    });
    shared_tactics_with_first(&mut events, &mut rngs, LEA);
    (events, rngs.positions())
}

// --- Spec #197 : assaut coopératif ---

/// Les cases voisines de la cité bleue (A + B) où poser Sam et Max ; Léa sur `NEAR_CITY`.
const COOP_SAM_HEX: Hex = Hex::new(4, -6);
const COOP_MAX_HEX: Hex = Hex::new(5, -6);

/// Spec #197 : la cité bleue niveau 5 (royaume 6) en A + B, ses défenseurs du dessus des piles
/// Violet, Violet et White, face visible.
fn cooperative_city(events: &mut Vec<Event>) {
    use arcanum_core::EnemyColor::{Violet, White};
    cooperative_city_of(events, 5, &[Violet, Violet, White]);
}

/// `cooperative_city`, de ce niveau et de ces défenseurs (spec #274 : la cité verte de la Conquête).
fn cooperative_city_of(events: &mut Vec<Event>, level: u8, defenders: &[arcanum_core::EnemyColor]) {
    events.extend(shared_city(TileId::Core(6), CITY_POSITION, CITY, level));
    let mut state = events.iter().fold(GameState::default(), apply);
    let mut tokens = Vec::new();
    for &color in defenders {
        let token = state.enemy_pile(color)[0];
        let placed = Event::DefenderPlaced { token, hex: CITY };
        state = apply(state, &placed);
        events.push(placed);
        tokens.push(token);
    }
    events.extend(
        tokens
            .into_iter()
            .map(|token| Event::EnemyTokenRevealed { hex: CITY, token }),
    );
}

/// Le joueur qui décide joue `action`.
fn cooperative_act(events: &mut Vec<Event>, rngs: &mut GameRngs, action: Action) {
    let state = events.iter().fold(GameState::default(), apply);
    let player = arcanum_core::pending_decision(&state)
        .expect("une décision attend")
        .player;
    let produced = decide(&state, player, &action, rngs)
        .unwrap_or_else(|error| panic!("{action:?} doit être légale : {error:?}"));
    events.extend(produced);
}

/// Spec #197 : Coopération totale à 3, l'ordre de C8 de la spec #198 (Léa, Max, le fantôme, Sam) ;
/// la cité bleue niveau 5 et ses trois défenseurs face visible ; Léa, Sam et Max sur trois cases
/// voisines ; Léa a joué : au tour de Max.
fn cooperative_proposal() -> (Vec<Event>, RngPositions) {
    use arcanum_core::Tactic::*;
    let (mut events, mut rngs) = cooperation_three();
    with_dummy_draw(&mut events, Planning);
    cooperative_city(&mut events);
    for (player, hex) in [(LEA, NEAR_CITY), (SAM, COOP_SAM_HEX), (MAX, COOP_MAX_HEX)] {
        events.push(Event::HeroFigurePlaced { player, hex });
    }
    shared_tactic(&mut events, &mut rngs, Rethink);
    shared_play(&mut events, &mut rngs, |action| {
        *action == Action::RethinkDiscard { cards: Vec::new() }
    });
    shared_tactic(&mut events, &mut rngs, GreatStart);
    shared_tactic(&mut events, &mut rngs, EarlyBird);
    shared_end_turn(&mut events, &mut rngs);
    (events, rngs.positions())
}

/// Spec #197 : Coopération totale à 2, Léa (Lève-tôt) puis Sam (Planification), le fantôme
/// Départ flamboyant ; la cité bleue niveau 5 ; Léa voisine sur `NEAR_CITY`, Sam sur
/// `COOP_SAM_HEX` ; chacun Marche ×2, Rage, Détermination, Endurance en main. Léa a proposé
/// (Léa 2, Sam 1), Sam a accepté, les parts sont tirées : au tour de Léa.
fn cooperative_accepted() -> (Vec<Event>, GameRngs) {
    use arcanum_core::Hero::*;
    let (mut events, mut rngs) = shared_setup(
        Scenario::full_cooperation(),
        &["Léa", "Sam"],
        &[Arythea, Tovak],
    );
    let hand = [
        card(March, 1),
        card(March, 2),
        card(Rage, 1),
        card(Determination, 1),
        card(Stamina, 1),
    ];
    with_hand(&mut events, LEA, &hand);
    with_hand(&mut events, SAM, &hand);
    with_dummy_draw(&mut events, arcanum_core::Tactic::GreatStart);
    cooperative_city(&mut events);
    events.push(Event::HeroFigurePlaced {
        player: LEA,
        hex: NEAR_CITY,
    });
    events.push(Event::HeroFigurePlaced {
        player: SAM,
        hex: COOP_SAM_HEX,
    });
    shared_tactics_with_first(&mut events, &mut rngs, LEA);
    cooperative_act(
        &mut events,
        &mut rngs,
        Action::ProposeCooperativeAssault {
            city: CITY,
            shares: vec![(LEA, 2), (SAM, 1)],
        },
    );
    cooperative_act(
        &mut events,
        &mut rngs,
        Action::AnswerCooperativeAssault { accept: true },
    );
    (events, rngs)
}

/// Spec #273 : Coopération totale à 2, manche 2 (Nuit), Léa (Au crépuscule) puis Sam (Appel du mana), le
/// fantôme Longue Nuit ; la cité bleue niveau 5 ; Sam voisin sur `COOP_SAM_HEX`, Léa au village, à
/// deux cases, avec Voyage souterrain, un cristal vert et un jeton noir : au tour de Léa.
fn cooperative_from_afar() -> (Vec<Event>, GameRngs) {
    use arcanum_core::{DeedCard, Hero::*, ManaColor, Spell, Tactic, TimeOfDay};
    let (mut events, mut rngs) = shared_setup(
        Scenario::full_cooperation(),
        &["Léa", "Sam"],
        &[Arythea, Tovak],
    );
    let hand = [
        CardId::new(DeedCard::Spell(Spell::UndergroundTravel), 1),
        card(March, 1),
        card(Rage, 1),
        card(Determination, 1),
        card(Stamina, 1),
    ];
    with_hand(&mut events, LEA, &hand);
    let hand = [
        card(March, 1),
        card(March, 2),
        card(Rage, 1),
        card(Determination, 1),
        card(Stamina, 1),
    ];
    with_hand(&mut events, SAM, &hand);
    shared_at_round(&mut events, 2, TimeOfDay::Night);
    with_dummy_draw(&mut events, Tactic::LongNight);
    cooperative_city(&mut events);
    for (player, hex) in [(LEA, VILLAGE), (SAM, COOP_SAM_HEX)] {
        events.push(Event::HeroFigurePlaced { player, hex });
    }
    events.push(Event::CrystalGained {
        player: LEA,
        color: BasicColor::Green,
    });
    events.push(Event::ManaTokenGained {
        player: LEA,
        color: ManaColor::Black,
    });
    shared_tactic(&mut events, &mut rngs, Tactic::ManaSearch);
    shared_tactic(&mut events, &mut rngs, Tactic::FromTheDusk);
    (events, rngs)
}

/// Spec #274 : Conquête éclair à 2 avec l'option, Léa (Arythea) et Sam (Tovak), Léa la première ;
/// la cité de niveau 3 aux défenseurs Gris, Gris, Brun ; Léa et Sam voisins ; mains comme
/// `cooperative_accepted` : au tour de Léa, avant toute proposition.
fn competitive_cooperative() -> (Vec<Event>, RngPositions) {
    use arcanum_core::Hero::*;
    let (mut events, mut rngs) = shared_setup(
        Scenario::blitz_conquest().with_cooperative_assault(),
        &["Léa", "Sam"],
        &[Arythea, Tovak],
    );
    let hand = [
        card(March, 1),
        card(March, 2),
        card(Rage, 1),
        card(Determination, 1),
        card(Stamina, 1),
    ];
    with_hand(&mut events, LEA, &hand);
    with_hand(&mut events, SAM, &hand);
    cooperative_city_of(
        &mut events,
        3,
        &[
            arcanum_core::EnemyColor::Grey,
            arcanum_core::EnemyColor::Grey,
            arcanum_core::EnemyColor::Brown,
        ],
    );
    // La cité verte des Conquêtes (le royaume 6 est bleu dans `shared_city`).
    for event in &mut events {
        if let Event::CityPlaced { color, .. } = event {
            *color = arcanum_core::BasicColor::Green;
        }
    }
    for (player, hex) in [(LEA, NEAR_CITY), (SAM, COOP_SAM_HEX)] {
        events.push(Event::HeroFigurePlaced { player, hex });
    }
    shared_tactics_with_first(&mut events, &mut rngs, LEA);
    (events, rngs.positions())
}

/// Le participant en cours entre dans la cité par Marche et engage le combat ; sa part vaincue,
/// posée en phase d'attaque avec sa Gloire.
fn cooperative_fight(events: &mut Vec<Event>, rngs: &mut GameRngs, player: PlayerId) {
    cooperative_act(events, rngs, basic(card(March, 1)));
    cooperative_act(events, rngs, Action::MoveHero { to: CITY });
    cooperative_act(events, rngs, Action::StartCombat);
    let state = events.iter().fold(GameState::default(), apply);
    let share = state
        .cooperative_assault()
        .expect("l'assaut coopératif")
        .enemies_of(player)
        .to_vec();
    events.push(Event::CombatPhaseStarted {
        player,
        phase: arcanum_core::CombatPhase::Attack,
    });
    events.extend(share.into_iter().map(|token| Event::EnemiesDefeated {
        player,
        enemies: vec![token],
        fame: u32::from(token.enemy().definition().fame),
    }));
}

/// `cooperative_accepted`, le combat de Léa gagné et fini : au tour de Sam d'attaquer.
fn cooperative_sam_to_attack() -> (Vec<Event>, GameRngs) {
    let (mut events, mut rngs) = cooperative_accepted();
    cooperative_fight(&mut events, &mut rngs, LEA);
    cooperative_act(&mut events, &mut rngs, Action::EndCombat);
    (events, rngs)
}

/// `cooperative_sam_to_attack`, Sam entré dans la cité, son ennemi vaincu en phase d'attaque :
/// finir le combat conquiert la cité.
fn cooperative_conquest() -> (Vec<Event>, RngPositions) {
    let (mut events, mut rngs) = cooperative_sam_to_attack();
    cooperative_fight(&mut events, &mut rngs, SAM);
    (events, rngs.positions())
}

const DUEL_PLAIN: Hex = Hex::new(1, 0);
const DUEL_KEEP: Hex = Hex::new(7, -5);

/// Spec #194 : Conquête éclair à 2, Léa (Arythea) et Sam (Norowas), graine 7 ; Léa joue la
/// première (Lève-tôt), Sam (Planification) ; leurs figurines sur `lea` et `sam`. Mains : Marche,
/// Rage, Polyvalence, Célérité, Endurance pour Léa ; Célérité, Détermination, Rage, Marche,
/// Endurance pour Sam. `decor` est posé avant les tactiques.
fn duel_setup(
    lea: Hex,
    sam: Hex,
    decor: impl FnOnce(&GameState) -> Vec<Event>,
) -> (Vec<Event>, GameRngs) {
    use arcanum_core::Tactic::{EarlyBird, Planning};
    duel_setup_with(lea, sam, decor, [EarlyBird, Planning])
}

/// `duel_setup`, Léa prenant `tactics[0]` et Sam `tactics[1]` (de nuit, spec #228).
fn duel_setup_with(
    lea: Hex,
    sam: Hex,
    decor: impl FnOnce(&GameState) -> Vec<Event>,
    tactics: [arcanum_core::Tactic; 2],
) -> (Vec<Event>, GameRngs) {
    use arcanum_core::Hero::*;
    let (mut events, mut rngs) = shared_setup(
        Scenario::blitz_conquest(),
        &["Léa", "Sam"],
        &[Arythea, Norowas],
    );
    with_hand(
        &mut events,
        LEA,
        &[
            card(March, 1),
            card(Rage, 1),
            card(BattleVersatility, 1),
            card(Swiftness, 1),
            card(Stamina, 1),
        ],
    );
    with_hand(
        &mut events,
        SAM,
        &[
            card(Swiftness, 1),
            card(Determination, 1),
            card(Rage, 1),
            card(March, 1),
            card(Stamina, 1),
        ],
    );
    for event in &mut events {
        if let Event::HeroFigurePlaced { player, hex } = event {
            *hex = if *player == LEA { lea } else { sam };
        }
    }
    let state = events.iter().fold(GameState::default(), apply);
    events.extend(decor(&state));
    for _ in 0..2 {
        let state = events.iter().fold(GameState::default(), apply);
        let picker = view(&state, LEA).current_player.expect("un joueur choisit");
        let tactic = if picker == LEA {
            tactics[0]
        } else {
            tactics[1]
        };
        shared_tactic(&mut events, &mut rngs, tactic);
    }
    (events, rngs)
}

/// Spec #439 : Un seul reviendra, la manche `round` posée, la même main de déplacement et d'attaque à
/// Léa et Sam, chaque figurine sur sa case de `figures` ; `tactics[i]` au joueur `i`.
fn portal_game(
    round: u32,
    figures: &[(PlayerId, Hex)],
    tactics: &[arcanum_core::Tactic],
) -> (Vec<Event>, GameRngs) {
    use arcanum_core::Hero::*;
    let players = figures.len();
    let (mut events, mut rngs) = shared_setup(
        Scenario::one_to_return(),
        &["Léa", "Sam", "Zoé"][..players],
        &[Arythea, Tovak, Norowas][..players],
    );
    let hand = [
        card(March, 1),
        card(Rage, 1),
        card(Rage, 2),
        card(Determination, 1),
        card(Stamina, 1),
    ];
    with_hand(&mut events, LEA, &hand);
    with_hand(&mut events, SAM, &hand);
    if round > 1 {
        shared_at_round(&mut events, round, arcanum_core::TimeOfDay::Night);
    }
    for event in &mut events {
        if let Event::HeroFigurePlaced { player, hex } = event
            && let Some((_, wanted)) = figures.iter().find(|(other, _)| other == player)
        {
            *hex = *wanted;
        }
    }
    for _ in tactics {
        let state = events.iter().fold(GameState::default(), apply);
        let picker = view(&state, LEA).current_player.expect("un joueur choisit");
        shared_tactic(&mut events, &mut rngs, tactics[usize::from(picker.0)]);
    }
    (events, rngs)
}

/// `player`, qui joue, vide son deck, puis annonce la fin de la manche.
fn portal_announced(events: &mut Vec<Event>, rngs: &mut GameRngs, player: PlayerId) {
    let state = events.iter().fold(GameState::default(), apply);
    events.extend(
        state
            .deck(player)
            .iter()
            .map(|&card| Event::CardDrawn { player, card }),
    );
    shared_play(events, rngs, |action| *action == Action::AnnounceEndOfRound);
}

/// `portail-qui-se-ferme` : manche 1 ; Zoé, hors du portail, annonce la fin ; Sam y reste ; dernier
/// tour de Léa, sur le portail aussi.
fn portal_closing() -> (Vec<Event>, RngPositions) {
    use arcanum_core::Tactic::{EarlyBird, GreatStart, Planning};
    let (mut events, mut rngs) = portal_game(
        1,
        &[(LEA, Hex::ORIGIN), (SAM, Hex::ORIGIN), (ZOE, DUEL_PLAIN)],
        &[GreatStart, Planning, EarlyBird],
    );
    portal_announced(&mut events, &mut rngs, ZOE);
    shared_play(&mut events, &mut rngs, |action| {
        matches!(
            action,
            Action::PlayCard {
                play: arcanum_core::CardPlay::Sideways(_),
                ..
            }
        )
    });
    shared_play(&mut events, &mut rngs, |action| {
        matches!(action, Action::EndTurn { .. })
    });
    (events, rngs.positions())
}

/// `portail-dispute` : manche 4, la dernière ; Sam tient le portail, Léa, voisine, joue la première.
fn portal_contested() -> (Vec<Event>, RngPositions) {
    use arcanum_core::Tactic::{FromTheDusk, LongNight};
    let (events, rngs) = portal_game(
        4,
        &[(LEA, DUEL_PLAIN), (SAM, Hex::ORIGIN)],
        &[FromTheDusk, LongNight],
    );
    (events, rngs.positions())
}

/// `portail-vide` : manche 4, Sam loin du portail a annoncé la fin ; dernier tour de Léa, à une case.
fn portal_empty() -> (Vec<Event>, RngPositions) {
    use arcanum_core::Tactic::{FromTheDusk, LongNight};
    let (mut events, mut rngs) = portal_game(
        4,
        &[(LEA, DUEL_PLAIN), (SAM, Hex::new(2, -2))],
        &[LongNight, FromTheDusk],
    );
    portal_announced(&mut events, &mut rngs, SAM);
    (events, rngs.positions())
}

/// Spec #228 : les unités de `player` recrutées depuis l'offre, une à une (paquet mélangé pour
/// la mettre en tête, carte de l'offre, recrutement gratuit).
fn recruited_units(state: &GameState, player: PlayerId, units: &[UnitCard]) -> Vec<Event> {
    let mut state = state.clone();
    let mut events = Vec::new();
    for &unit in units {
        let card = arcanum_core::CommonCard::Unit(unit);
        let deck = card.deck();
        let mut order: Vec<_> = state.common_deck(deck).to_vec();
        order.retain(|other| *other != card);
        order.insert(0, card);
        for event in [
            Event::CommonDeckShuffled { deck, order },
            Event::OfferCardDealt {
                offer: arcanum_core::Offer::Units,
                card,
            },
            Event::UnitRecruited {
                player,
                unit,
                cost: 0,
            },
        ] {
            state = apply(state, &event);
            events.push(event);
        }
    }
    events
}

/// Le combat engagé (Léa entre sur la plaine de Sam, défense `full`), puis des passes jusqu'à
/// l'attaque de Léa en `phase`.
fn duel_until_lea_attacks(
    events: &mut Vec<Event>,
    rngs: &mut GameRngs,
    full: bool,
    phase: arcanum_core::DuelPhase,
) {
    duel_basic(events, rngs, card(March, 1));
    duel_action(events, rngs, Action::MoveHero { to: DUEL_PLAIN });
    duel_action(events, rngs, Action::AttackPlayer { defender: SAM });
    duel_action(events, rngs, Action::AttendDuel { full });
    loop {
        let state = events.iter().fold(GameState::default(), apply);
        let duel = state.duel().expect("combat entre joueurs");
        if duel.phase == phase && duel.attacker == LEA {
            return;
        }
        duel_action(events, rngs, Action::PassDuelAttack);
    }
}

fn spell_card(spell: arcanum_core::Spell) -> CardId {
    CardId::new(arcanum_core::DeedCard::Spell(spell), 1)
}

/// `duel-effets-unites` : de nuit (manche 2), Sam a les Paysans et les Arbalétriers d'Utem ;
/// défense partielle, deux passes à distance ; en mêlée, Léa attaque avec Secousse et Tourbillon
/// en main, un jeton vert, un blanc et un noir (Tornade).
fn duel_unit_effects() -> (Vec<Event>, RngPositions) {
    use arcanum_core::Tactic::{FromTheDusk, LongNight};
    let units = [
        UnitCard::new(Unit::Peasants, 1),
        UnitCard::new(Unit::UtemCrossbowmen, 1),
    ];
    let (mut events, mut rngs) = duel_setup_with(
        Hex::new(0, 0),
        DUEL_PLAIN,
        |state| {
            let night = Event::RoundStarted {
                round: 2,
                time_of_day: arcanum_core::TimeOfDay::Night,
            };
            let mut events = recruited_units(&apply(state.clone(), &night), SAM, &units);
            events.insert(0, night);
            for spell in [arcanum_core::Spell::Tremor, arcanum_core::Spell::Whirlwind] {
                events.push(Event::CardDrawn {
                    player: LEA,
                    card: spell_card(spell),
                });
            }
            events
        },
        [FromTheDusk, LongNight],
    );
    duel_until_lea_attacks(
        &mut events,
        &mut rngs,
        false,
        arcanum_core::DuelPhase::Melee,
    );
    events.push(token_for(LEA, BasicColor::Green));
    events.push(token_for(LEA, BasicColor::White));
    events.push(Event::ManaTokenGained {
        player: LEA,
        color: arcanum_core::ManaColor::Black,
    });
    (events, rngs.positions())
}

/// `duel-annuler-unite` : Sam a les Arbalétriers d'Utem ; défense complète, Sam attaque à distance
/// avec Célérité renforcée (3) et ses Arbalétriers (2) ; Léa pare, avec Tourbillon et Bouclier de
/// glace en main, un jeton blanc et un bleu.
fn duel_cancel_unit() -> (Vec<Event>, RngPositions) {
    let crossbowmen = UnitCard::new(Unit::UtemCrossbowmen, 1);
    let (mut events, mut rngs) = duel_setup(Hex::new(0, 0), DUEL_PLAIN, |state| {
        let mut events = recruited_units(state, SAM, &[crossbowmen]);
        for card in [
            spell_card(arcanum_core::Spell::Whirlwind),
            CardId::new(
                arcanum_core::DeedCard::Advanced(arcanum_core::AdvancedAction::IceShield),
                1,
            ),
        ] {
            events.push(Event::CardDrawn { player: LEA, card });
        }
        events
    });
    duel_engaged(&mut events, &mut rngs);
    events.push(token_for(SAM, BasicColor::White));
    let swiftness = card(Swiftness, 1);
    shared_play(&mut events, &mut rngs, |action| match action {
        Action::PlayCard {
            card: played,
            play: arcanum_core::CardPlay::Strong { option: 0, .. },
        } => *played == swiftness,
        _ => false,
    });
    shared_play(
        &mut events,
        &mut rngs,
        |action| matches!(action, Action::ActivateUnit { unit, ability: 1, .. } if *unit == crossbowmen),
    );
    duel_action(&mut events, &mut rngs, Action::DeclareDuelAttack);
    events.push(token_for(LEA, BasicColor::White));
    events.push(token_for(LEA, BasicColor::Blue));
    (events, rngs.positions())
}

/// Le joueur qui décide joue `card` de base, d'option 0.
fn duel_basic(events: &mut Vec<Event>, rngs: &mut GameRngs, wanted: CardId) {
    shared_play(
        events,
        rngs,
        |action| matches!(action, Action::PlayCard { card, play: arcanum_core::CardPlay::Basic { option: 0, .. } } if *card == wanted),
    );
}

fn duel_sideways(
    events: &mut Vec<Event>,
    rngs: &mut GameRngs,
    effect: arcanum_core::SidewaysEffect,
) {
    shared_play(
        events,
        rngs,
        |action| matches!(action, Action::PlayCard { play: arcanum_core::CardPlay::Sideways(e), .. } if *e == effect),
    );
}

fn duel_action(events: &mut Vec<Event>, rngs: &mut GameRngs, wanted: Action) {
    shared_play(events, rngs, |action| *action == wanted);
}

/// Léa entre sur la plaine de Sam (Marche) et l'attaque ; Sam choisit la défense complète.
fn duel_engaged(events: &mut Vec<Event>, rngs: &mut GameRngs) {
    duel_basic(events, rngs, card(March, 1));
    duel_action(events, rngs, Action::MoveHero { to: DUEL_PLAIN });
    duel_action(events, rngs, Action::AttackPlayer { defender: SAM });
    duel_action(events, rngs, Action::AttendDuel { full: true });
}

fn token_for(player: PlayerId, color: BasicColor) -> Event {
    Event::ManaTokenGained {
        player,
        color: arcanum_core::ManaColor::Basic(color),
    }
}

/// `duel-attaque` : Léa au portail, Sam sur la plaine voisine (1, 0).
fn duel_attack() -> (Vec<Event>, RngPositions) {
    let (events, rngs) = duel_setup(Hex::new(0, 0), DUEL_PLAIN, |_| Vec::new());
    (events, rngs.positions())
}

/// `duel-distance` : le combat engagé, défense complète ; Sam attaque le premier, un jeton blanc
/// pour Célérité renforcée.
fn duel_ranged() -> (Vec<Event>, RngPositions) {
    let (mut events, mut rngs) = duel_setup(Hex::new(0, 0), DUEL_PLAIN, |_| Vec::new());
    duel_engaged(&mut events, &mut rngs);
    events.push(token_for(SAM, BasicColor::White));
    (events, rngs.positions())
}

/// `duel-melee` : Sam a les Golems gardiens, l'Anneau de rubis en défausse ; deux passes à distance,
/// puis Léa attaque de 8 en mêlée (Rage renforcée, Polyvalence, deux cartes de côté) et Sam ne pare
/// pas : Léa assigne 8 dégâts.
fn duel_melee() -> (Vec<Event>, RngPositions) {
    let golems = UnitCard::new(Unit::GuardianGolems, 1);
    let ring = CardId::new(
        arcanum_core::DeedCard::Artifact(arcanum_core::Artifact::RubyRing),
        1,
    );
    let (mut events, mut rngs) = duel_setup(Hex::new(0, 0), DUEL_PLAIN, |state| {
        let unit = arcanum_core::CommonCard::Unit(golems);
        let deck = unit.deck();
        let mut order: Vec<_> = state.common_deck(deck).to_vec();
        order.retain(|other| *other != unit);
        order.insert(0, unit);
        vec![
            Event::CommonDeckShuffled { deck, order },
            Event::OfferCardDealt {
                offer: arcanum_core::Offer::Units,
                card: unit,
            },
            Event::UnitRecruited {
                player: SAM,
                unit: golems,
                cost: 0,
            },
            Event::CardDrawn {
                player: SAM,
                card: ring,
            },
            Event::CardDiscarded {
                player: SAM,
                card: ring,
            },
        ]
    });
    duel_engaged(&mut events, &mut rngs);
    duel_action(&mut events, &mut rngs, Action::PassDuelAttack);
    duel_action(&mut events, &mut rngs, Action::PassDuelAttack);
    events.push(token_for(LEA, BasicColor::Red));
    let rage = card(Rage, 1);
    shared_play(&mut events, &mut rngs, |action| match action {
        Action::PlayCard {
            card: played,
            play: arcanum_core::CardPlay::Strong { option: 0, .. },
        } => *played == rage,
        _ => false,
    });
    duel_basic(&mut events, &mut rngs, card(BattleVersatility, 1));
    for _ in 0..2 {
        duel_sideways(&mut events, &mut rngs, arcanum_core::SidewaysEffect::Attack);
    }
    duel_action(&mut events, &mut rngs, Action::DeclareDuelAttack);
    duel_action(&mut events, &mut rngs, Action::DeclareDuelBlock);
    (events, rngs.positions())
}

/// `duel-nul` : défense complète, deux passes à distance ; en mêlée, Léa attaque d'une carte de
/// côté, Sam ne pare pas, Léa laisse le dégât, puis Sam passe : Léa peut passer, le combat finit
/// nul (spec #252, C4, C23).
fn duel_draw() -> (Vec<Event>, RngPositions) {
    let (mut events, mut rngs) = duel_setup(Hex::new(0, 0), DUEL_PLAIN, |_| Vec::new());
    duel_engaged(&mut events, &mut rngs);
    duel_action(&mut events, &mut rngs, Action::PassDuelAttack);
    duel_action(&mut events, &mut rngs, Action::PassDuelAttack);
    duel_sideways(&mut events, &mut rngs, arcanum_core::SidewaysEffect::Attack);
    duel_action(&mut events, &mut rngs, Action::DeclareDuelAttack);
    duel_action(&mut events, &mut rngs, Action::DeclareDuelBlock);
    duel_action(&mut events, &mut rngs, Action::EndDuelDamage);
    duel_action(&mut events, &mut rngs, Action::PassDuelAttack);
    (events, rngs.positions())
}

/// `duel-forteresse` : la campagne 3 en (2, 0) du réseau, sa forteresse (7, −5) conquise par Sam
/// qui s'y tient ; Léa voisine (6, −5) y entre (Marche et Endurance de côté), l'attaque ; défense
/// complète, Sam passe : Léa attaque, siège seul ; un jeton rouge pour Polyvalence renforcée.
fn duel_keep() -> (Vec<Event>, RngPositions) {
    let (mut events, mut rngs) = duel_setup(Hex::new(6, -5), DUEL_KEEP, |_| {
        vec![
            Event::TileRevealed {
                tile: TileId::Countryside(3),
                position: TilePosition::from_lattice(2, 0),
            },
            Event::SiteConquered {
                player: SAM,
                hex: DUEL_KEEP,
            },
        ]
    });
    duel_basic(&mut events, &mut rngs, card(March, 1));
    duel_sideways(&mut events, &mut rngs, arcanum_core::SidewaysEffect::Move);
    duel_action(&mut events, &mut rngs, Action::MoveHero { to: DUEL_KEEP });
    duel_action(
        &mut events,
        &mut rngs,
        Action::AttackPlayer { defender: SAM },
    );
    duel_action(&mut events, &mut rngs, Action::AttendDuel { full: true });
    duel_action(&mut events, &mut rngs, Action::PassDuelAttack);
    events.push(token_for(LEA, BasicColor::Red));
    (events, rngs.positions())
}

/// Spec #200 : un siège de l'ordinateur au niveau Hasard, de graine `seed`.
fn ai_seat(seed: u64) -> arcanum_core::Seat {
    leveled_ai_seat(arcanum_core::AiLevel::Random, seed)
}

/// Spec #201 : un siège de l'ordinateur au niveau `level`, de graine `seed`.
fn leveled_ai_seat(level: arcanum_core::AiLevel, seed: u64) -> arcanum_core::Seat {
    arcanum_core::Seat::Ai(arcanum_core::AiSeat { level, seed })
}

/// Spec #200 : la mise en place de `scenario`, graine 7, avec ces sièges (nom vide : « Ordinateur
/// n » à l'écran).
fn seated_setup(
    scenario: Scenario,
    names: &[&str],
    heroes: &[arcanum_core::Hero],
    seats: Vec<arcanum_core::Seat>,
) -> (Vec<Event>, GameRngs) {
    let config = GameConfig {
        heroes: heroes.to_vec(),
        player_names: names.iter().map(|name| name.to_string()).collect(),
        seats,
        ..GameConfig::solo(7, scenario, heroes[0])
    };
    let mut rngs = config.rngs();
    let events = new_game(&config, &mut rngs);
    (events, rngs)
}

/// Spec #200 : Léa (Arythea) et Ordinateur 2 (Tovak, Hasard), Première reconnaissance ;
/// l'ordinateur prend Planification (4), Léa Lève-tôt (1) : au tour de Léa.
fn ai_solo() -> (Vec<Event>, RngPositions) {
    use arcanum_core::Hero::*;
    use arcanum_core::Tactic::*;
    let (mut events, mut rngs) = seated_setup(
        Scenario::first_reconnaissance(),
        &["Léa", ""],
        &[Arythea, Tovak],
        vec![arcanum_core::Seat::Human, ai_seat(71)],
    );
    shared_tactic(&mut events, &mut rngs, Planning);
    shared_tactic(&mut events, &mut rngs, EarlyBird);
    (events, rngs.positions())
}

/// Spec #201 : comme `ai_solo`, Ordinateur 2 au niveau `level` (Normal ; Difficile, spec #303).
fn ai_leveled(level: arcanum_core::AiLevel) -> (Vec<Event>, RngPositions) {
    use arcanum_core::Hero::*;
    use arcanum_core::Tactic::*;
    let (mut events, mut rngs) = seated_setup(
        Scenario::first_reconnaissance(),
        &["Léa", ""],
        &[Arythea, Tovak],
        vec![arcanum_core::Seat::Human, leveled_ai_seat(level, 71)],
    );
    shared_tactic(&mut events, &mut rngs, Planning);
    shared_tactic(&mut events, &mut rngs, EarlyBird);
    (events, rngs.positions())
}

/// Spec #200 : Conquête éclair, Léa (Arythea) et Ordinateur 2 (Tovak, Hasard) avec deux unités
/// (Paysans, Herboristes) et une compétence (Motivation) ; Léa joue la première.
fn ai_units() -> (Vec<Event>, RngPositions) {
    use arcanum_core::Hero::*;
    use arcanum_core::Tactic::*;
    let (mut events, mut rngs) = seated_setup(
        Scenario::blitz_conquest(),
        &["Léa", ""],
        &[Arythea, Tovak],
        vec![arcanum_core::Seat::Human, ai_seat(72)],
    );
    let state = events.iter().fold(GameState::default(), apply);
    let units = [
        UnitCard {
            unit: Unit::Peasants,
            copy: 0,
        },
        UnitCard {
            unit: Unit::Herbalists,
            copy: 0,
        },
    ];
    events.extend(recruited_units(&state, SAM, &units));
    events.push(Event::SkillGained {
        player: SAM,
        skill: arcanum_core::Skill::MotivationTovak,
    });
    for _ in 0..2 {
        let state = events.iter().fold(GameState::default(), apply);
        let picker = view(&state, LEA).current_player.expect("un joueur choisit");
        shared_tactic(
            &mut events,
            &mut rngs,
            if picker == LEA { EarlyBird } else { Planning },
        );
    }
    (events, rngs.positions())
}

/// Spec #200 (C13) : Conquête éclair, Léa (Arythea), Sam (Tovak) et Ordinateur 3 (Goldyx,
/// Hasard) ; Léa Lève-tôt (1), Sam Planification (4), l'ordinateur Départ flamboyant (5) ; Léa a
/// fini son tour : au tour de Sam, juste avant celui de l'ordinateur.
fn ai_two_humans() -> (Vec<Event>, RngPositions) {
    use arcanum_core::Hero::*;
    use arcanum_core::Tactic::*;
    let (mut events, mut rngs) = seated_setup(
        Scenario::blitz_conquest(),
        &["Léa", "Sam", ""],
        &[Arythea, Tovak, Goldyx],
        vec![
            arcanum_core::Seat::Human,
            arcanum_core::Seat::Human,
            ai_seat(73),
        ],
    );
    for _ in 0..3 {
        let state = events.iter().fold(GameState::default(), apply);
        let picker = view(&state, LEA).current_player.expect("un joueur choisit");
        let tactic = match picker {
            LEA => EarlyBird,
            SAM => Planning,
            _ => GreatStart,
        };
        shared_tactic(&mut events, &mut rngs, tactic);
    }
    shared_play(&mut events, &mut rngs, |action| {
        matches!(action, Action::EndTurn { .. })
    });
    (events, rngs.positions())
}

/// Spec #200 (C23) : `duel-attaque` où Sam est Ordinateur 2 (Norowas, Hasard).
fn ai_duel() -> (Vec<Event>, RngPositions) {
    let (mut events, rngs) = duel_attack();
    for event in &mut events {
        if let Event::GameStarted { config } = event {
            config.seats = vec![arcanum_core::Seat::Human, ai_seat(74)];
            config.player_names[1] = String::new();
        }
    }
    (events, rngs)
}

/// Spec #206 : Conquête éclair avec interactions, à plusieurs, les tactiques prises dans l'ordre
/// des places (de jour, Lève-tôt, Planification, Départ flamboyant) : au tour de Léa.
fn rivals_turn(
    names: &[&str],
    heroes: &[arcanum_core::Hero],
    seats: Vec<arcanum_core::Seat>,
    decor: impl FnOnce(&mut Vec<Event>),
) -> (Vec<Event>, RngPositions) {
    use arcanum_core::Tactic::*;
    let scenario = Scenario::blitz_conquest().with_interactions();
    let (mut events, mut rngs) = seated_setup(scenario, names, heroes, seats);
    decor(&mut events);
    for _ in names {
        let state = events.iter().fold(GameState::default(), apply);
        let picker = view(&state, LEA).current_player.expect("un joueur choisit");
        let day = state.time_of_day() == arcanum_core::TimeOfDay::Day;
        let tactic = match picker {
            LEA if day => EarlyBird,
            SAM if day => Planning,
            _ if day => GreatStart,
            LEA => FromTheDusk,
            SAM => LongNight,
            _ => ManaSearch,
        };
        shared_tactic(&mut events, &mut rngs, tactic);
    }
    (events, rngs.positions())
}

/// `competition-competences` : Léa (Arythea) a Rituel de souffrance, Mana imposé et deux
/// Blessures ; Sam (Goldyx) a Source gelée, un cristal bleu et de quoi le dépenser.
fn rival_skills() -> (Vec<Event>, RngPositions) {
    use arcanum_core::Hero::*;
    use arcanum_core::Skill::*;
    rivals_turn(&["Léa", "Sam"], &[Arythea, Goldyx], Vec::new(), |events| {
        with_hand(
            events,
            SAM,
            &[
                card(Stamina, 1),
                card(Rage, 1),
                card(March, 1),
                card(ManaDraw, 1),
                card(Promise, 1),
            ],
        );
        for (player, skill) in [
            (LEA, HealingRitual),
            (LEA, ManaExploit),
            (SAM, SourceFreeze),
        ] {
            events.push(Event::SkillGained { player, skill });
        }
        events.push(Event::DuelWoundsTaken {
            player: LEA,
            wounds: vec![wound(1), wound(2)],
        });
        events.push(Event::CrystalGained {
            player: SAM,
            color: BasicColor::Blue,
        });
    })
}

/// `competition-meteo` : Léa (Norowas) a Danse de la pluie ; Sam (Tovak) et elle sont à côté de la
/// cité bleue.
fn rival_weather() -> (Vec<Event>, RngPositions) {
    use arcanum_core::Hero::*;
    rivals_turn(&["Léa", "Sam"], &[Norowas, Tovak], Vec::new(), |events| {
        for player in [LEA, SAM] {
            with_hand(
                events,
                player,
                &[
                    card(March, 1),
                    card(March, 2),
                    card(Stamina, 1),
                    card(Rage, 1),
                    card(Promise, 1),
                ],
            );
        }
        events.extend(shared_city(TileId::Core(6), CITY_POSITION, CITY, 3));
        for (player, hex) in [(LEA, COOP_SAM_HEX), (SAM, NEAR_CITY)] {
            events.push(Event::HeroFigurePlaced { player, hex });
        }
        events.push(Event::SkillGained {
            player: LEA,
            skill: arcanum_core::Skill::PrayerOfWeather,
        });
    })
}

/// `competition-sorts` : de nuit, Léa (Tovak) a Lecture d'esprit, Fuite de mana et leur mana ; Sam
/// a deux cartes bleues et un cristal, Max n'a pas de carte bleue ni de cristal.
fn rival_spells() -> (Vec<Event>, RngPositions) {
    use arcanum_core::Hero::*;
    use arcanum_core::Spell::{ManaMeltdown, MindRead};
    let names = ["Léa", "Sam", "Max"];
    rivals_turn(&names, &[Tovak, Goldyx, Norowas], Vec::new(), |events| {
        with_hand(
            events,
            LEA,
            &[
                spell_card(MindRead),
                spell_card(ManaMeltdown),
                card(March, 1),
                card(Rage, 1),
                card(Promise, 1),
            ],
        );
        with_hand(
            events,
            SAM,
            &[
                card(Stamina, 1),
                card(Determination, 1),
                card(March, 1),
                card(Rage, 1),
                card(Rage, 2),
            ],
        );
        with_hand(
            events,
            MAX,
            &[
                card(March, 1),
                card(March, 2),
                card(Rage, 1),
                card(Rage, 2),
                card(Swiftness, 1),
            ],
        );
        shared_at_round(events, 2, arcanum_core::TimeOfDay::Night);
        events.push(Event::CrystalGained {
            player: SAM,
            color: BasicColor::Red,
        });
        for spell in [MindRead, ManaMeltdown] {
            let color = spell_card(spell)
                .card()
                .definition()
                .expect("un sort")
                .color;
            events.push(token_for(LEA, color));
        }
        events.push(Event::ManaTokenGained {
            player: LEA,
            color: arcanum_core::ManaColor::Black,
        });
    })
}

/// `competition-energie` : Léa (Tovak) contre deux ordinateurs Normal ; elle a Flux d'énergie, son
/// mana et une unité épuisée, chacun d'eux une unité ; Ordinateur 2 lui a donné une Blessure.
fn rival_energy() -> (Vec<Event>, RngPositions) {
    use arcanum_core::Hero::*;
    use arcanum_core::Spell::EnergyFlow;
    let seats = vec![
        arcanum_core::Seat::Human,
        leveled_ai_seat(arcanum_core::AiLevel::Normal, 75),
        leveled_ai_seat(arcanum_core::AiLevel::Normal, 76),
    ];
    let unit = |unit| UnitCard { unit, copy: 0 };
    rivals_turn(
        &["Léa", "", ""],
        &[Tovak, Arythea, Norowas],
        seats,
        |events| {
            with_hand(
                events,
                LEA,
                &[
                    spell_card(EnergyFlow),
                    card(March, 1),
                    card(Rage, 1),
                    card(Promise, 1),
                    card(Stamina, 1),
                ],
            );
            let owned = [
                (LEA, unit(Unit::Peasants)),
                (SAM, unit(Unit::UtemGuardsmen)),
                (MAX, unit(Unit::Herbalists)),
            ];
            for (player, card) in owned {
                let state = events.iter().fold(GameState::default(), apply);
                events.extend(recruited_units(&state, player, &[card]));
            }
            events.push(Event::UnitActivated {
                enemy: None,
                player: LEA,
                unit: unit(Unit::Peasants),
                ability: 0,
                option: 0,
                effect: arcanum_core::Effect::Nothing,
            });
            let color = spell_card(EnergyFlow)
                .card()
                .definition()
                .expect("un sort")
                .color;
            events.push(token_for(LEA, color));
            events.push(Event::WoundGiven {
                from: SAM,
                to: LEA,
                source: arcanum_core::RivalSource::Skill(arcanum_core::Skill::HealingRitual),
                payment: None,
            });
        },
    )
}

fn prepared() -> Vec<Prepared> {
    vec![
        Prepared {
            name: "combat-deux-ennemis",
            rngs: None,
            events: arena(
                PLAIN_W,
                &[
                    card(March, 1),
                    card(March, 2),
                    card(Promise, 1),
                    card(Concentration, 1),
                    card(Rage, 1),
                ],
                &[(prowlers(), ORCS_2), (diggers(), HILL)],
            ),
            check: |runner| {
                // MKUE p. 8, 2.c : les deux ennemis voisins peuvent être défiés dès le début du tour.
                let legal = legal_actions(runner.state(), SOLO);
                for enemy in [ORCS_2, HILL] {
                    assert!(
                        legal.contains(&Action::Challenge { enemy }),
                        "défier {enemy:?} : {legal:?}"
                    );
                }
            },
        },
        Prepared {
            name: "combat-elements",
            rngs: None,
            events: {
                // Spec 032 : Cogneurs (résistance physique) et Dragons de glace voisins ; un cristal
                // rouge et un bleu pour renforcer deux cartes dans le tour.
                let mut events = arena(
                    PLAIN_W,
                    &[
                        card(BattleVersatility, 1),
                        card(Rage, 1),
                        card(Determination, 1),
                        card(Stamina, 1),
                        card(March, 1),
                    ],
                    &[
                        (EnemyToken::new(arcanum_core::Enemy::Ironclads, 1), ORCS_2),
                        (EnemyToken::new(arcanum_core::Enemy::IceDragon, 1), HILL),
                    ],
                );
                events.extend([BasicColor::Red, BasicColor::Blue].map(|color| {
                    Event::CrystalGained {
                        player: SOLO,
                        color,
                    }
                }));
                turn_start(events)
            },
            check: |runner| {
                let legal = legal_actions(runner.state(), SOLO);
                for enemy in [ORCS_2, HILL] {
                    assert!(legal.contains(&Action::Challenge { enemy }));
                }
            },
        },
        Prepared {
            name: "combat-capacites",
            rngs: None,
            events: {
                // Spec 033 : Invocateurs orques (la créature tirée sera un Minotaure, brutal) et
                // Chevaucheurs de loups (vifs) voisins ; un cristal bleu pour Détermination renforcée.
                let mut events = arena(
                    PLAIN_W,
                    &[
                        card(Determination, 1),
                        card(Rage, 1),
                        card(March, 1),
                        card(Stamina, 1),
                        card(Swiftness, 1),
                    ],
                    &[(orc_summoners(), ORCS_2), (wolf_riders(), HILL)],
                );
                let minotaur = EnemyToken::new(arcanum_core::Enemy::Minotaur, 1);
                let mut brown = vec![minotaur];
                brown.extend(
                    arcanum_core::GameContent::embedded()
                        .enemy_tokens(arcanum_core::EnemyColor::Brown)
                        .into_iter()
                        .filter(|token| *token != minotaur),
                );
                events.push(Event::EnemyPileShuffled {
                    color: arcanum_core::EnemyColor::Brown,
                    order: brown,
                });
                events.push(Event::CrystalGained {
                    player: SOLO,
                    color: BasicColor::Blue,
                });
                turn_start(events)
            },
            check: |runner| {
                let legal = legal_actions(runner.state(), SOLO);
                for enemy in [ORCS_2, HILL] {
                    assert!(legal.contains(&Action::Challenge { enemy }));
                }
            },
        },
        Prepared {
            name: "main-blessures",
            rngs: None,
            events: arena(
                VILLAGE,
                &[
                    wound(1),
                    wound(2),
                    card(March, 1),
                    card(Promise, 1),
                    card(Rage, 1),
                ],
                &[],
            ),
            check: |runner| {
                let hand = runner.state().hand(SOLO);
                assert_eq!(hand.len(), 5);
                assert!(hand.contains(&wound(1)) && hand.contains(&wound(2)));
            },
        },
        Prepared {
            // Spec 034 : soin et repos.
            name: "soins",
            rngs: None,
            events: arena(
                VILLAGE,
                &[
                    wound(1),
                    wound(2),
                    wound(3),
                    card(Tranquility, 1),
                    card(Rage, 1),
                ],
                &[],
            ),
            check: |runner| {
                let hand = runner.state().hand(SOLO);
                assert_eq!(hand.len(), 5);
                assert!(hand.contains(&card(Tranquility, 1)));
                assert!(runner.state().can_rest(SOLO));
            },
        },
        Prepared {
            // Spec 034 : un Minotaure (brutal, 5 Blessures non paré) assomme le héros.
            name: "combat-assomme",
            rngs: None,
            events: arena(
                PLAIN_W,
                &[
                    card(March, 1),
                    card(March, 2),
                    card(Stamina, 1),
                    card(Promise, 1),
                    card(Rage, 1),
                ],
                &[(EnemyToken::new(arcanum_core::Enemy::Minotaur, 1), ORCS_2)],
            ),
            check: |runner| {
                let legal = legal_actions(runner.state(), SOLO);
                assert!(legal.contains(&Action::Challenge { enemy: ORCS_2 }));
            },
        },
        Prepared {
            // Spec 035 : gloire 6, niveau 2 ; vaincre les Rôdeurs (+2) mène au niveau 3.
            name: "niveau-3",
            rngs: None,
            events: {
                let mut events = arena(
                    VILLAGE,
                    &[
                        card(Swiftness, 1),
                        card(March, 1),
                        card(Rage, 1),
                        card(Promise, 1),
                        card(Stamina, 1),
                    ],
                    &[(prowlers(), ORCS_2)],
                );
                events.extend(settled_progress(6, 2));
                turn_start(events)
            },
            check: |runner| {
                let state = runner.state();
                assert_eq!((state.fame(SOLO), state.level(SOLO)), (6, 2));
                let legal = legal_actions(state, SOLO);
                assert!(legal.contains(&Action::Challenge { enemy: ORCS_2 }));
            },
        },
        Prepared {
            // Spec 050 : gloire 1, niveau 1 ; vaincre les Rôdeurs (+2) mène au niveau 2, et la fin
            // du tour ouvre la fenêtre du niveau pair : une compétence, puis une action avancée
            // de l'offre (spec #20).
            name: "niveau-pair",
            rngs: None,
            events: {
                let mut events = arena(
                    VILLAGE,
                    &[
                        card(Swiftness, 1),
                        card(March, 1),
                        card(Rage, 1),
                        card(Promise, 1),
                        card(Stamina, 1),
                    ],
                    &[(prowlers(), ORCS_2)],
                );
                events.extend(sandbox_offers());
                events.extend(settled_progress(1, 1));
                turn_start(events)
            },
            check: |runner| {
                let state = runner.state();
                assert_eq!((state.fame(SOLO), state.level(SOLO)), (1, 1));
                assert_eq!(state.offer(arcanum_core::Offer::AdvancedActions).len(), 3);
                let legal = legal_actions(state, SOLO);
                assert!(legal.contains(&Action::Challenge { enemy: ORCS_2 }));
            },
        },
        Prepared {
            // Spec 051 : trois compétences gagnées, le niveau 4 attend la fin du tour (fenêtre du
            // niveau pair, spec #20).
            name: "competences",
            rngs: None,
            events: turn_start(skills()),
            check: |runner| {
                let state = runner.state();
                assert_eq!((state.fame(SOLO), state.level(SOLO)), (15, 3));
                assert_eq!(state.skills(SOLO).len(), 3);
                assert_eq!(state.skill_pile(SOLO).len(), 7);
                assert!(
                    state
                        .skills(SOLO)
                        .iter()
                        .any(|owned| owned.state == arcanum_core::SkillState::Flipped)
                );
                let legal = legal_actions(state, SOLO);
                assert!(legal.contains(&Action::Challenge { enemy: ORCS_2 }));
            },
        },
        Prepared {
            // Spec 058 : Tovak, cartes de côté (Flexibilité, Magie inutile), Botte secrète contre
            // les Cogneurs (résistants au physique), Surcharge de mana ; une Blessure en main.
            name: "competences-cote",
            rngs: None,
            events: {
                use arcanum_core::Skill::*;
                turn_start(second_batch(
                    arcanum_core::Hero::Tovak,
                    vec![
                        wound(1),
                        card(Rage, 1),
                        card(March, 1),
                        card(Stamina, 1),
                        card(Swiftness, 1),
                    ],
                    &[IDontGiveADamn, WhoNeedsMagic, ResistanceBreak, ManaOverload],
                    1,
                    &[],
                    ironclads(),
                ))
            },
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.hero(SOLO), Some(arcanum_core::Hero::Tovak));
                assert_eq!(state.skills(SOLO).len(), 4);
                assert!(legal_actions(state, SOLO).contains(&Action::Challenge { enemy: ORCS_2 }));
            },
        },
        Prepared {
            // Spec 058 : Goldyx près du lac, Pouvoir universel, Vol, Embrasure de la Source,
            // Fortune clinquante ; cristaux rouge, bleu et blanc.
            name: "competences-goldyx",
            rngs: None,
            events: {
                use arcanum_core::Skill::*;
                turn_start(second_batch(
                    arcanum_core::Hero::Goldyx,
                    vec![
                        card(March, 1),
                        card(Rage, 1),
                        card(Promise, 1),
                        card(Stamina, 1),
                        card(Swiftness, 1),
                    ],
                    &[UniversalPower, Flight, SourceOpening, GlitteringFortune],
                    1,
                    &[BasicColor::Red, BasicColor::Blue, BasicColor::White],
                    prowlers(),
                ))
            },
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.hero(SOLO), Some(arcanum_core::Hero::Goldyx));
                assert_eq!(state.skills(SOLO).len(), 4);
                assert!(legal_actions(state, SOLO).contains(&Action::Interact));
            },
        },
        Prepared {
            // Spec 058 : Norowas niveau 5, Charisme, Marche en avant, Loyauté sans faille, Temps
            // calme ; trois unités prêtes, deux unités dans l'offre pour le jeton de Loyauté.
            name: "competences-norowas",
            rngs: None,
            events: {
                use arcanum_core::Skill::*;
                let mut events = second_batch(
                    arcanum_core::Hero::Norowas,
                    vec![
                        card(Promise, 1),
                        card(Threaten, 1),
                        card(March, 1),
                        card(Rage, 1),
                        card(Determination, 1),
                    ],
                    &[Leadership, ForwardMarch, BondsOfLoyalty, CalmingTheWeather],
                    5,
                    &[],
                    prowlers(),
                );
                events.extend(unit_events(
                    &[
                        UnitCard::new(Unit::Peasants, 1),
                        UnitCard::new(Unit::UtemCrossbowmen, 1),
                        UnitCard::new(Unit::Foresters, 1),
                    ],
                    &[
                        UnitCard::new(Unit::Herbalists, 1),
                        UnitCard::new(Unit::UtemGuardsmen, 1),
                    ],
                ));
                turn_start(events)
            },
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.hero(SOLO), Some(arcanum_core::Hero::Norowas));
                assert_eq!(state.units(SOLO).len(), 3);
                assert_eq!(state.bonds_unit(SOLO), None);
                let legal = legal_actions(state, SOLO);
                assert!(legal.contains(&Action::Interact));
                assert!(legal.contains(&Action::Challenge { enemy: ORCS_2 }));
            },
        },
        Prepared {
            // Spec 058 : Arythea, Souffrance sublimée, Invocation, Polarisation, Rituel de
            // guérison ; deux Blessures en main, un cristal bleu.
            name: "competences-arythea",
            rngs: None,
            events: {
                use arcanum_core::Skill::*;
                turn_start(second_batch(
                    arcanum_core::Hero::Arythea,
                    vec![
                        wound(1),
                        wound(2),
                        card(Rage, 1),
                        card(March, 1),
                        card(Swiftness, 1),
                    ],
                    &[PowerOfPain, Invocation, Polarization, RitualOfPain],
                    1,
                    &[BasicColor::Blue],
                    prowlers(),
                ))
            },
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.hero(SOLO), Some(arcanum_core::Hero::Arythea));
                assert_eq!(state.skills(SOLO).len(), 4);
                assert!(legal_actions(state, SOLO).contains(&Action::Challenge { enemy: ORCS_2 }));
            },
        },
        Prepared {
            // Spec 040 : Norowas sur le village, voisin des Rôdeurs ; un cristal blanc et un rouge.
            name: "interaction",
            rngs: None,
            events: {
                let mut events: Vec<Event> = arena(
                    VILLAGE,
                    &[
                        card(NobleManners, 1),
                        card(Threaten, 1),
                        card(Promise, 1),
                        card(March, 1),
                        card(Rage, 1),
                    ],
                    &[(prowlers(), ORCS_2)],
                )
                .into_iter()
                .map(|event| match event {
                    Event::GameStarted { config } => Event::GameStarted {
                        config: GameConfig {
                            heroes: vec![arcanum_core::Hero::Norowas],
                            ..config
                        },
                    },
                    other => other,
                })
                .collect();
                events.extend([BasicColor::White, BasicColor::Red].map(|color| {
                    Event::CrystalGained {
                        player: SOLO,
                        color,
                    }
                }));
                turn_start(events)
            },
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.hero(SOLO), Some(arcanum_core::Hero::Norowas));
                let legal = legal_actions(state, SOLO);
                assert!(legal.contains(&Action::Interact));
                assert!(legal.contains(&Action::Challenge { enemy: ORCS_2 }));
            },
        },
        Prepared {
            // Spec 042 : niveau 3 sur le village, voisin des Rôdeurs ; Paysans disponibles et
            // Golems gardiens blessés dans la zone, Gardes d'Utem dans l'offre ; un cristal vert.
            name: "unites",
            rngs: None,
            events: {
                let mut events = arena(
                    VILLAGE,
                    &[
                        card(Promise, 1),
                        card(Threaten, 1),
                        card(Tranquility, 1),
                        card(Rage, 1),
                        card(Determination, 1),
                    ],
                    &[(prowlers(), ORCS_2)],
                );
                events.extend(settled_progress(0, 3));
                let golems = UnitCard::new(Unit::GuardianGolems, 1);
                events.extend(unit_events(
                    &[UnitCard::new(Unit::Peasants, 1), golems],
                    &[UnitCard::new(Unit::UtemGuardsmen, 1)],
                ));
                events.push(Event::UnitWounded {
                    player: SOLO,
                    unit: golems,
                    wounds: 1,
                });
                events.push(Event::CrystalGained {
                    player: SOLO,
                    color: BasicColor::Green,
                });
                turn_start(events)
            },
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.units(SOLO).len(), 2);
                assert!(state.units(SOLO)[1].is_wounded());
                assert_eq!(state.command_tokens(SOLO), 2);
                let legal = legal_actions(state, SOLO);
                assert!(legal.contains(&Action::Interact));
                assert!(legal.contains(&Action::Challenge { enemy: ORCS_2 }));
            },
        },
        Prepared {
            // Spec #27 : comme `unites`, mais des Gardes d'Utem prêts dans la zone des unités et
            // la figurine voisine des Chevaucheurs de loups (3, −3) : le bouton de la Parade vive
            // montre « ×2 si » et l'icône Vif.
            name: "unites-vif",
            rngs: None,
            events: {
                let mut events = arena(
                    VILLAGE,
                    &[
                        card(Promise, 1),
                        card(Threaten, 1),
                        card(Tranquility, 1),
                        card(Rage, 1),
                        card(Determination, 1),
                    ],
                    &[(token(arcanum_core::Enemy::WolfRiders, 1), ORCS_2)],
                );
                events.extend(settled_progress(0, 3));
                events.extend(unit_events(&[UnitCard::new(Unit::UtemGuardsmen, 1)], &[]));
                turn_start(events)
            },
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.units(SOLO).len(), 1);
                let legal = legal_actions(state, SOLO);
                assert!(legal.contains(&Action::Challenge { enemy: ORCS_2 }));
            },
        },
        Prepared {
            // Spec 041 : campagnes 3, 4 et 5 explorées, figurine sur le monastère de la
            // campagne 5 ; une action avancée dans l'offre d'unités, Paysans dans la zone.
            name: "monastere",
            rngs: None,
            events: turn_start(monastery()),
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.figure(SOLO), Some(MONASTERY));
                assert_eq!(state.reputation(SOLO).value(), 0);
                assert!(
                    state
                        .offer(arcanum_core::Offer::Units)
                        .iter()
                        .any(|card| card.deed().is_some())
                );
                assert_eq!(state.units(SOLO).len(), 1);
                let legal = legal_actions(state, SOLO);
                assert!(legal.contains(&Action::Interact));
                assert!(legal.contains(&Action::BurnMonastery));
            },
        },
        Prepared {
            // Spec 043 : à deux pas de la forteresse, Gardes face cachée ; de quoi marcher (6),
            // parer et attaquer (Rage et Détermination, un cristal rouge et un bleu, Épéistes
            // d'Utem) ; la tour de mage garde ses Mages de feu cachés.
            name: "forteresse",
            rngs: None,
            events: {
                let mut events = fortified(
                    TWO_FROM_KEEP,
                    &[
                        card(March, 1),
                        card(Stamina, 1),
                        card(Swiftness, 1),
                        card(Rage, 1),
                        card(Determination, 1),
                    ],
                    &[
                        (guardsmen(), KEEP),
                        (
                            EnemyToken::new(arcanum_core::Enemy::FireMages, 1),
                            MAGE_TOWER,
                        ),
                    ],
                    &[],
                );
                events.extend(unit_events(&[UnitCard::new(Unit::UtemSwordsmen, 1)], &[]));
                events.extend([BasicColor::Red, BasicColor::Blue].map(|color| {
                    Event::CrystalGained {
                        player: SOLO,
                        color,
                    }
                }));
                turn_start(events)
            },
            check: |runner| {
                let state = runner.state();
                assert!(state.is_face_down(KEEP) && state.is_face_down(MAGE_TOWER));
                assert_eq!(state.figure(SOLO), Some(TWO_FROM_KEEP));
                assert_eq!(state.units(SOLO).len(), 1);
            },
        },
        Prepared {
            // Spec 043 : forteresse conquise, tour de mage conquise ce tour (la fenêtre du sort en
            // récompense s'ouvre à la fin du tour), figurine sur la tour ; offres de la vraie mise
            // en place, Golems gardiens, Illusionnistes et Épéistes d'Utem dans l'offre d'unités ;
            // de l'influence en main, un cristal rouge et un blanc.
            name: "tour-conquise",
            rngs: None,
            events: {
                let mut events = fortified(
                    MAGE_TOWER,
                    &[
                        card(Promise, 1),
                        card(Threaten, 1),
                        card(Rage, 1),
                        card(March, 1),
                        card(Determination, 1),
                    ],
                    &[],
                    &[KEEP],
                );
                events.extend(sandbox_offers().into_iter().filter(|event| match event {
                    Event::CommonDeckShuffled { deck, .. } => !matches!(
                        deck,
                        arcanum_core::CommonDeck::RegularUnits
                            | arcanum_core::CommonDeck::EliteUnits
                    ),
                    Event::OfferCardDealt { offer, .. } => *offer != arcanum_core::Offer::Units,
                    _ => true,
                }));
                events.extend(unit_events(
                    &[],
                    &[
                        UnitCard::new(Unit::GuardianGolems, 1),
                        UnitCard::new(Unit::Illusionists, 1),
                        UnitCard::new(Unit::UtemSwordsmen, 1),
                    ],
                ));
                events.extend([BasicColor::Red, BasicColor::White].map(|color| {
                    Event::CrystalGained {
                        player: SOLO,
                        color,
                    }
                }));
                events.push(TURN_STARTED);
                events.push(Event::SiteConquered {
                    player: SOLO,
                    hex: MAGE_TOWER,
                });
                events
            },
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.conquered_sites().len(), 2);
                assert_eq!(state.spell_rewards(SOLO), 1);
                assert_eq!(state.offer(arcanum_core::Offer::Spells).len(), 3);
                assert!(legal_actions(state, SOLO).contains(&Action::Interact));
            },
        },
        Prepared {
            // Spec 044 : campagne 7 en 2A, figurine sur son donjon (6, −3) ; un Minotaure en tête
            // de la pile marron ; Paysans dans la zone, un jeton or, un cristal rouge et un bleu :
            // parer (Détermination renforcée) et attaquer (Rage renforcée, une carte de côté).
            name: "donjon",
            rngs: None,
            events: {
                let mut events = Adventure {
                    hand: vec![
                        card(Determination, 1),
                        card(Rage, 1),
                        card(March, 1),
                        card(Swiftness, 1),
                        card(Stamina, 1),
                    ],
                    owned: vec![UnitCard::new(Unit::Peasants, 1)],
                    ..Adventure::default()
                }
                .events();
                events.push(Event::ManaTokenGained {
                    player: SOLO,
                    color: arcanum_core::ManaColor::Gold,
                });
                events.extend([BasicColor::Red, BasicColor::Blue].map(|color| {
                    Event::CrystalGained {
                        player: SOLO,
                        color,
                    }
                }));
                turn_start(events)
            },
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.figure(SOLO), Some(DUNGEON));
                assert_eq!(state.units(SOLO).len(), 1);
                assert!(legal_actions(state, SOLO).contains(&Action::EnterAdventureSite));
            },
        },
        Prepared {
            // Spec 044 : tuile royaume 1 en 2B, Sombre Terrier (1, −6) conquis ce tour, fin du
            // tour lancée ; graine 15 : dés rouge, or, et la fenêtre de la couleur attend.
            name: "sombre-terrier",
            events: spawning_grounds_won().0,
            rngs: Some(spawning_grounds_won().1),
            // Issue privée 131 : la partie s'arrête sur l'écran visé, la fenêtre de la couleur du
            // cristal ; choisir lance le dernier dé (blanc), tiré de la suite du hasard sauvegardée.
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.figure(SOLO), Some(SPAWNING_GROUNDS));
                assert_eq!(state.shields().get(&SPAWNING_GROUNDS), Some(&SOLO));
                assert_eq!(state.crystal_choices(SOLO), 1);
                assert_eq!(
                    legal_actions(state, SOLO),
                    [
                        BasicColor::Red,
                        BasicColor::Blue,
                        BasicColor::White,
                        BasicColor::Green
                    ]
                    .map(|color| Action::ChooseCrystalColor { color })
                );
                let choice = Action::ChooseCrystalColor {
                    color: BasicColor::Green,
                };
                let mut rngs = GameRngs::resume(15, &runner.rng_positions());
                let chosen = decide(state, SOLO, &choice, &mut rngs).expect("légale");
                assert!(
                    chosen.contains(&Event::RewardDieRolled {
                        player: SOLO,
                        color: arcanum_core::ManaColor::Basic(BasicColor::White),
                    }),
                    "{chosen:?}"
                );
                // Puis les deux artefacts tirés attendent le choix (MKUE p. 11, 5).
                let after = chosen.iter().fold(state.clone(), apply);
                let takes = legal_actions(&after, SOLO);
                assert_eq!(takes.len(), 2, "{takes:?}");
                assert!(
                    takes
                        .iter()
                        .all(|action| matches!(action, Action::TakeArtifact { .. }))
                );
            },
        },
        Prepared {
            // Spec 044 : figurine sur la clairière de la campagne 1 (1, −3), une Blessure en main
            // et une dans la défausse : finir le tour propose de la jeter ; le tour suivant
            // commence avec un jeton de mana or.
            name: "clairiere",
            rngs: None,
            events: {
                let mut events = Adventure {
                    figure: GLADE,
                    hand: vec![
                        card(March, 1),
                        card(Rage, 1),
                        card(Promise, 1),
                        wound(1),
                        card(Stamina, 1),
                    ],
                    ..Adventure::default()
                }
                .events();
                events.push(Event::CardDrawn {
                    player: SOLO,
                    card: wound(2),
                });
                events.push(Event::CardDiscarded {
                    player: SOLO,
                    card: wound(2),
                });
                turn_start(events)
            },
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.figure(SOLO), Some(GLADE));
                assert!(state.hand(SOLO).contains(&wound(1)));
                assert!(state.discard_pile(SOLO).contains(&wound(2)));
            },
        },
        Prepared {
            // Spec 052, exemple : figurine sur le village de la campagne 1, Pont de glace en main
            // (dé bleu dans la Source pour le renforcer), Rôdeurs sur (1, −4) : entrer dans le lac
            // (2, −4), défier, finir le tour sur le lac (retraite forcée) ; Temporisation et
            // Intimidation pour la fin du tour.
            name: "lac",
            rngs: None,
            events: arena(
                VILLAGE,
                &[
                    advanced(arcanum_core::AdvancedAction::FrostBridge),
                    advanced(arcanum_core::AdvancedAction::SteadyTempo),
                    advanced(arcanum_core::AdvancedAction::Intimidate),
                    card(March, 1),
                    card(Rage, 1),
                ],
                &[(prowlers(), ORCS_1)],
            ),
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.figure(SOLO), Some(VILLAGE));
                let frost_bridge = advanced(arcanum_core::AdvancedAction::FrostBridge);
                assert!(legal_actions(state, SOLO).iter().any(|action| matches!(
                    action,
                    Action::PlayCard { card, play: arcanum_core::CardPlay::Strong { .. } }
                        if *card == frost_bridge
                )));
            },
        },
        Prepared {
            // Spec 052 : Agilité, Embuscade et Diplomatie en main sur le village, Rôdeurs voisins
            // en (3, −3) : jouer les cartes, défier, convertir le Mouvement en Attaque et
            // l'Influence en Parade.
            name: "agilite",
            rngs: None,
            events: arena(
                VILLAGE,
                &[
                    advanced(arcanum_core::AdvancedAction::Agility),
                    advanced(arcanum_core::AdvancedAction::Ambush),
                    advanced(arcanum_core::AdvancedAction::Diplomacy),
                    card(March, 1),
                    card(Promise, 1),
                ],
                &[(prowlers(), ORCS_2)],
            ),
            check: |runner| {
                let legal = legal_actions(runner.state(), SOLO);
                assert!(legal.contains(&Action::Challenge { enemy: ORCS_2 }));
            },
        },
        Prepared {
            // Spec 053, exemple : Rôdeurs et Invocateurs orques ensemble en (3, −3) ; Illusionnistes
            // et Paysans disponibles ; Bouclier de glace, Au cœur du combat, Coup de sang, Magie
            // pure et Rage en main ; un cristal bleu pour le second mana de Magie pure.
            name: "actions-avancees",
            rngs: None,
            events: {
                let mut events = arena(
                    PLAIN_W,
                    &[
                        advanced(arcanum_core::AdvancedAction::IceShield),
                        advanced(arcanum_core::AdvancedAction::IntoTheHeat),
                        advanced(arcanum_core::AdvancedAction::BloodRage),
                        advanced(arcanum_core::AdvancedAction::PureMagic),
                        card(Rage, 1),
                    ],
                    &[(prowlers(), ORCS_2), (orc_summoners(), ORCS_2)],
                );
                events.extend(settled_progress(0, 3));
                events.extend(unit_events(
                    &[
                        UnitCard::new(Unit::Illusionists, 1),
                        UnitCard::new(Unit::Peasants, 1),
                    ],
                    &[],
                ));
                events.push(Event::CrystalGained {
                    player: SOLO,
                    color: BasicColor::Blue,
                });
                turn_start(events)
            },
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.units(SOLO).len(), 2);
                let legal = legal_actions(state, SOLO);
                assert!(legal.contains(&Action::Challenge { enemy: ORCS_2 }));
            },
        },
        Prepared {
            // Spec 056 : actions avancées de mana et de cartes, offres choisies.
            name: "actions-avancees-mana",
            rngs: None,
            events: {
                use arcanum_core::AdvancedAction::*;
                let mut events = arena(
                    PLAIN_W,
                    &[
                        advanced(MaximalEffect),
                        advanced(Training),
                        advanced(BloodRitual),
                        advanced(ManaStorm),
                        advanced(Decompose),
                        card(March, 1),
                        card(Rage, 1),
                    ],
                    &[],
                );
                events.extend(advanced_offer(&[
                    advanced(PathFinding),
                    advanced(FireBolt),
                    advanced(Agility),
                ]));
                let spell = |spell| CardId::new(arcanum_core::DeedCard::Spell(spell), 1);
                events.extend(spell_offer(&[
                    spell(arcanum_core::Spell::Fireball),
                    spell(arcanum_core::Spell::Snowstorm),
                    spell(arcanum_core::Spell::Tremor),
                ]));
                for color in [BasicColor::Red, BasicColor::Blue] {
                    events.push(Event::CrystalGained {
                        player: SOLO,
                        color,
                    });
                }
                turn_start(events)
            },
            check: |runner| {
                use arcanum_core::{AdvancedAction::*, CardPlay};
                let state = runner.state();
                let plays = |of: CardId| -> Vec<CardPlay> {
                    legal_actions(state, SOLO)
                        .into_iter()
                        .filter_map(|action| match action {
                            Action::PlayCard { card, play } if card == of => Some(play),
                            _ => None,
                        })
                        .collect()
                };
                // Effet maximum sur Marche, Entraînement en détruisant Marche pour Chemins de
                // traverse, Tempête de mana sur un dé de la Source, Décomposition sur Rage.
                assert!(plays(advanced(MaximalEffect)).iter().any(|play| matches!(
                    play,
                    CardPlay::Basic { with: Some(target), .. } if target.card == card(March, 1)
                )));
                assert!(plays(advanced(Training)).iter().any(|play| matches!(
                    play,
                    CardPlay::Basic { discard: Some(destroyed), gain: Some(gained), .. }
                        if *destroyed == card(March, 1) && *gained == advanced(PathFinding)
                )));
                assert!(
                    plays(advanced(ManaStorm))
                        .iter()
                        .any(|play| matches!(play, CardPlay::Basic { die: Some(_), .. }))
                );
                assert!(plays(advanced(Decompose)).iter().any(|play| matches!(
                    play,
                    CardPlay::Basic { discard: Some(destroyed), .. } if *destroyed == card(Rage, 1)
                )));
            },
        },
        Prepared {
            // Spec #6 : Tovak de jour, hors combat, Effet maximum avec Instinct, Concentration,
            // Tranquillité, Marche, Endurance ; un cristal rouge pour Effet maximum renforcé.
            name: "effet-maximum",
            rngs: None,
            events: maximal_effect_decor(),
            check: maximal_effect_check,
        },
        Prepared {
            // Spec #6 : même départ, pour Effet maximum renforcé avec Instinct (C1), une seule
            // Effet maximum se jouant par partie.
            name: "effet-maximum-instinct",
            rngs: None,
            events: maximal_effect_decor(),
            check: maximal_effect_check,
        },
        Prepared {
            // Spec 054 : de nuit, assaut de la tour de mage défendue par des Mages de feu (combat
            // engagé, phase à distance) ; sorts en main, Don pour la magie et Rage, offre de sorts
            // Éclair de feu, Tempête de neige, Secousse ; un cristal de chaque couleur et un jeton
            // noir.
            name: "sorts",
            rngs: None,
            events: {
                use arcanum_core::Spell::*;
                let spell = |spell| CardId::new(arcanum_core::DeedCard::Spell(spell), 1);
                let fire_mages = EnemyToken::new(arcanum_core::Enemy::FireMages, 1);
                // La figurine sur la tour, comme après le déplacement qui lance l'assaut : sur
                // sa case de départ, l'écran la croirait déjà en retraite.
                let mut events = Fortified {
                    figure: MAGE_TOWER,
                    time: arcanum_core::TimeOfDay::Night,
                    hand: vec![
                        spell(Expose),
                        spell(Demolish),
                        spell(Chill),
                        spell(BurningShield),
                        spell(Whirlwind),
                        advanced(arcanum_core::AdvancedAction::MagicTalent),
                        card(Rage, 1),
                    ],
                    keep: None,
                    tower: Some((fire_mages, true)),
                    spells: vec![spell(Fireball), spell(Snowstorm), spell(Tremor)],
                    ..Fortified::default()
                }
                .events();
                for color in [
                    BasicColor::Red,
                    BasicColor::Blue,
                    BasicColor::White,
                    BasicColor::Green,
                ] {
                    events.push(Event::CrystalGained {
                        player: SOLO,
                        color,
                    });
                }
                events.push(Event::ManaTokenGained {
                    player: SOLO,
                    color: arcanum_core::ManaColor::Black,
                });
                events.push(TURN_STARTED);
                events.push(Event::AssaultStarted {
                    player: SOLO,
                    site: MAGE_TOWER,
                    from: NEAR_TOWER,
                });
                events.push(Event::CombatStarted {
                    player: SOLO,
                    enemies: vec![(MAGE_TOWER, fire_mages)],
                });
                events
            },
            check: |runner| {
                use arcanum_core::{CardPlay, Spell::*};
                let state = runner.state();
                assert!(state.combat(SOLO).is_some());
                assert_eq!(state.figure(SOLO), Some(MAGE_TOWER));
                let casts = |of: arcanum_core::Spell| {
                    legal_actions(state, SOLO).into_iter().any(|action| {
                        matches!(action, Action::PlayCard { card, play: CardPlay::Cast { .. } }
                            if card == CardId::new(arcanum_core::DeedCard::Spell(of), 1))
                    })
                };
                // Exposition et Frisson visent les Mages de feu ; Démolition et Tourbillon aussi
                // se lancent en phase à distance.
                for spell in [Expose, Chill, Demolish, Whirlwind] {
                    assert!(casts(spell), "{spell:?}");
                }
            },
        },
        Prepared {
            // Spec 057 : de nuit au village (un dé noir dans la Source pour un sort renforcé), Voyage souterrain, Méditation, Puits de mana, Appel
            // aux armes et Distorsion spatiale en main ; Marche, Rage et Endurance dans la
            // défausse (pour Méditation) ; un cristal de chaque couleur ; Paysans et Forestiers
            // dans l'offre d'unités (pour Appel aux armes).
            name: "sorts-deplacement",
            rngs: None,
            events: {
                use arcanum_core::Spell::*;
                let spell = |spell| CardId::new(arcanum_core::DeedCard::Spell(spell), 1);
                let discarded = [card(March, 1), card(Rage, 1), card(Stamina, 1)];
                let mut hand = vec![
                    spell(UndergroundTravel),
                    spell(Meditation),
                    spell(ManaClaim),
                    spell(CallToArms),
                    spell(SpaceBending),
                ];
                hand.extend(discarded);
                use arcanum_core::ManaColor::{Basic, Black};
                let mut events = Sandbox {
                    figure: Some(VILLAGE),
                    hand,
                    time: arcanum_core::TimeOfDay::Night,
                    dice: vec![
                        Basic(BasicColor::Green),
                        Basic(BasicColor::Red),
                        Basic(BasicColor::Blue),
                        Basic(BasicColor::White),
                        Black,
                    ],
                    ..Sandbox::default()
                }
                .events();
                events.extend(
                    discarded
                        .iter()
                        .map(|&card| Event::CardDiscarded { player: SOLO, card }),
                );
                for color in [
                    BasicColor::Red,
                    BasicColor::Blue,
                    BasicColor::White,
                    BasicColor::Green,
                ] {
                    events.push(Event::CrystalGained {
                        player: SOLO,
                        color,
                    });
                }
                events.extend(unit_events(
                    &[],
                    &[
                        UnitCard::new(Unit::Peasants, 1),
                        UnitCard::new(Unit::Foresters, 1),
                    ],
                ));
                turn_start(events)
            },
            check: |runner| {
                use arcanum_core::{CardPlay, Spell::*};
                let state = runner.state();
                assert_eq!(state.figure(SOLO), Some(VILLAGE));
                assert_eq!(state.hand(SOLO).len(), 5);
                let casts = |of: arcanum_core::Spell| {
                    legal_actions(state, SOLO).into_iter().any(|action| {
                        matches!(action, Action::PlayCard { card, play: CardPlay::Cast { .. } }
                            if card == CardId::new(arcanum_core::DeedCard::Spell(of), 1))
                    })
                };
                for spell in [
                    UndergroundTravel,
                    Meditation,
                    ManaClaim,
                    CallToArms,
                    SpaceBending,
                ] {
                    assert!(casts(spell), "{spell:?}");
                }
            },
        },
        Prepared {
            // Spec 057, issue privée 258 : de nuit, voisin de trois ennemis des orques (3, −3), Ailes du
            // vent et Restauration en main, trois unités épuisées : les ennemis d'Ailes de la nuit
            // se cochent sur l'écran de combat, les unités de Renaissance dans le panneau du bas.
            name: "sorts-cibles",
            rngs: None,
            events: {
                use arcanum_core::ManaColor::{Basic, Black};
                use arcanum_core::Spell::*;
                let spell = |spell| CardId::new(arcanum_core::DeedCard::Spell(spell), 1);
                let units = [
                    UnitCard::new(Unit::UtemCrossbowmen, 1),
                    UnitCard::new(Unit::Peasants, 1),
                    UnitCard::new(Unit::GuardianGolems, 1),
                ];
                let mut events = Sandbox {
                    figure: Some(PLAIN_W),
                    hand: vec![
                        spell(WingsOfWind),
                        spell(Restoration),
                        card(March, 1),
                        card(Rage, 1),
                        card(Stamina, 1),
                    ],
                    placed: vec![
                        (prowlers(), ORCS_2),
                        (token(arcanum_core::Enemy::Swordsmen, 1), ORCS_2),
                        (wolf_riders(), ORCS_2),
                    ],
                    time: arcanum_core::TimeOfDay::Night,
                    dice: vec![
                        Basic(BasicColor::Green),
                        Basic(BasicColor::Red),
                        Basic(BasicColor::Blue),
                        Basic(BasicColor::White),
                        Black,
                    ],
                    ..Sandbox::default()
                }
                .events();
                events.extend(unit_events(&units, &[]));
                events.extend(units.iter().map(|&unit| Event::UnitActivated {
                    player: SOLO,
                    unit,
                    ability: 0,
                    option: 0,
                    effect: arcanum_core::Effect::Nothing,
                    enemy: None,
                }));
                // Un seul dé de la Source par tour : le noir des deux sorts renforcés en jetons,
                // le blanc d'Ailes du vent en cristal.
                for _ in 0..2 {
                    events.push(Event::ManaTokenGained {
                        player: SOLO,
                        color: Black,
                    });
                }
                events.push(Event::CrystalGained {
                    player: SOLO,
                    color: BasicColor::White,
                });
                turn_start(events)
            },
            check: |runner| {
                use arcanum_core::{CardPlay, Spell::*};
                let state = runner.state();
                assert_eq!(state.figure(SOLO), Some(PLAIN_W));
                assert!(state.units(SOLO).iter().all(|owned| !owned.ready));
                let restoration = CardId::new(arcanum_core::DeedCard::Spell(Restoration), 1);
                assert!(legal_actions(state, SOLO).into_iter().any(|action| {
                    matches!(action, Action::PlayCard { card, play: CardPlay::Cast { targets, .. } }
                        if card == restoration && targets.units.len() >= 2)
                }));
            },
        },
        Prepared {
            // Spec 055 : huit artefacts en main avec Marche et Rage, Paysans portant la
            // Bannière de protection, Gardes d'Utem sans bannière ; Coup de sang dans l'offre
            // d'actions avancées (Livre de sagesse), Rôdeurs et Soldats voisins.
            name: "artefacts",
            rngs: None,
            events: {
                use arcanum_core::Artifact::*;
                let peasants = UnitCard::new(Unit::Peasants, 1);
                let guardsmen = UnitCard::new(Unit::UtemGuardsmen, 1);
                // Dix cartes au plus : la fin du tour énumère les sous-ensembles de la main.
                let mut hand: Vec<CardId> = [
                    BannerOfGlory,
                    BannerOfFear,
                    BannerOfProtection,
                    RubyRing,
                    SwordOfJustice,
                    HornOfWrath,
                    EndlessGemPouch,
                    BookOfWisdom,
                    AmuletOfDarkness,
                ]
                .map(artifact)
                .to_vec();
                hand.extend([card(March, 1), card(Rage, 1)]);
                let mut events = Sandbox {
                    figure: Some(PLAIN_W),
                    hand,
                    placed: vec![
                        (prowlers(), ORCS_2),
                        (token(arcanum_core::Enemy::Swordsmen, 1), ORCS_2),
                    ],
                    ..Sandbox::default()
                }
                .events();
                events.extend(unit_events(&[peasants, guardsmen], &[]));
                events.extend(advanced_offer(&[advanced(
                    arcanum_core::AdvancedAction::BloodRage,
                )]));
                events.push(Event::BannerAssigned {
                    player: SOLO,
                    card: artifact(BannerOfProtection),
                    unit: peasants,
                });
                turn_start(events)
            },
            check: |runner| {
                let state = runner.state();
                let protection = artifact(arcanum_core::Artifact::BannerOfProtection);
                assert!(
                    state
                        .units(SOLO)
                        .iter()
                        .any(|owned| owned.banner == Some(protection))
                );
                assert!(
                    legal_actions(state, SOLO)
                        .iter()
                        .any(|action| matches!(action, Action::AssignBanner { .. }))
                );
                assert!(legal_actions(state, SOLO).iter().any(|action| matches!(
                    action,
                    Action::PlayCard {
                        play: arcanum_core::CardPlay::ThrowAway { .. },
                        ..
                    }
                )));
            },
        },
        Prepared {
            // Spec 062 : nuit, cité bleue niveau 5 face cachée (Mages de glace, Mages de feu,
            // Glaceurs), figurine au village, à deux pas ; Marche ×2 et Endurance pour y aller,
            // Rage et Détermination ; un cristal bleu et un rouge ; Catapultes dans la zone.
            name: "cite-bleue",
            rngs: None,
            events: {
                let mut events = City {
                    figure: VILLAGE,
                    time: arcanum_core::TimeOfDay::Night,
                    hand: vec![
                        card(March, 1),
                        card(March, 2),
                        card(Determination, 1),
                        card(Rage, 1),
                        card(Stamina, 1),
                    ],
                    ..City::default()
                }
                .events();
                events.extend(city_offers(&[UnitCard::new(Unit::Catapults, 1)], &[]));
                events.extend(crystals(&[BasicColor::Blue, BasicColor::Red]));
                turn_start(events)
            },
            check: |runner| {
                let state = runner.state();
                assert!(state.is_face_down(CITY));
                assert_eq!(state.figure(SOLO), Some(VILLAGE));
                assert_eq!(state.time_of_day(), arcanum_core::TimeOfDay::Night);
                assert_eq!(state.units(SOLO).len(), 1);
            },
        },
        Prepared {
            // Spec 062 : jour, voisine de la cité blanche niveau 5 (Gardiens, deux Canonniers),
            // défenseurs retournés ; Marche pour l'assaut, Bouclier de glace avec un cristal bleu.
            name: "cite-blanche",
            rngs: None,
            events: {
                let mut events = City {
                    tile: TileId::Core(7),
                    figure: NEAR_WHITE_CITY,
                    defenders: vec![
                        guardsmen(),
                        EnemyToken::new(arcanum_core::Enemy::Gunners, 1),
                        EnemyToken::new(arcanum_core::Enemy::Gunners, 2),
                    ],
                    face_up: true,
                    hand: vec![
                        card(March, 1),
                        advanced(arcanum_core::AdvancedAction::IceShield),
                        card(Rage, 1),
                        card(Determination, 1),
                        card(Stamina, 1),
                    ],
                    ..City::default()
                }
                .events();
                events.extend(crystals(&[BasicColor::Blue]));
                turn_start(events)
            },
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.figure(SOLO), Some(NEAR_WHITE_CITY));
                assert!(!state.is_face_down(CITY));
                assert_eq!(state.city(CITY).map(|city| city.level), Some(5));
            },
        },
        Prepared {
            // Spec #112 : la capture `map.jpg` de la page web.
            name: "vitrine-plateau",
            rngs: None,
            events: vitrine_plateau(),
            check: |runner| {
                let state = runner.state();
                assert_eq!((state.fame(SOLO), state.level(SOLO)), (50, 7));
                assert_eq!(state.units(SOLO).len(), 3);
                assert_eq!(state.skills(SOLO).len(), 3);
                assert_eq!(state.figure(SOLO), Some(VITRINE_FIGURE));
            },
        },
        Prepared {
            // Spec #28 : jour, cité bleue niveau 10 et ses cinq défenseurs face cachée (Gardes,
            // Mages de glace, Mages de feu, Glaceurs, Canonniers), figurine au village, à deux pas.
            name: "cite-cinq-defenseurs",
            rngs: None,
            events: {
                let events = City {
                    figure: VILLAGE,
                    level: 10,
                    defenders: vec![
                        guardsmen(),
                        EnemyToken::new(arcanum_core::Enemy::IceMages, 1),
                        EnemyToken::new(arcanum_core::Enemy::FireMages, 1),
                        EnemyToken::new(arcanum_core::Enemy::Freezers, 1),
                        EnemyToken::new(arcanum_core::Enemy::Gunners, 1),
                    ],
                    ..City::default()
                }
                .events();
                turn_start(events)
            },
            check: |runner| {
                let state = runner.state();
                assert!(state.is_face_down(CITY));
                assert_eq!(state.figure(SOLO), Some(VILLAGE));
                assert_eq!(state.city(CITY).map(|city| city.level), Some(10));
                assert_eq!(view(state, SOLO).face_down_defenders[&CITY].len(), 5);
            },
        },
        Prepared {
            // Spec 062 : cité blanche conquise ; interagir (+3 des Boucliers), recruter les
            // Bûcherons, ajouter une unité d'élite ; finir le tour : limite de main 7.
            name: "cite-blanche-conquise",
            rngs: None,
            events: conquered_city(TileId::Core(7)),
            check: conquered_city_check,
        },
        Prepared {
            // Spec 062 : cité rouge conquise ; Promesse et Menace renforcées (cristaux blanc et
            // rouge) et les 3 Boucliers : 12 Influence, un artefact.
            name: "cite-rouge-conquise",
            rngs: None,
            events: conquered_city(TileId::Core(8)),
            check: conquered_city_check,
        },
        Prepared {
            // Spec 062 : cité verte conquise ; une action avancée de l'offre, puis la carte du
            // dessus de la pioche.
            name: "cite-verte-conquise",
            rngs: None,
            events: conquered_city(TileId::Core(5)),
            check: conquered_city_check,
        },
        Prepared {
            // Spec 063.
            name: "cite-en-vue",
            rngs: None,
            events: city_in_view(),
            check: |runner| {
                let state = runner.state();
                assert_eq!(
                    state.scenario().map(|scenario| scenario.id()),
                    Some(ScenarioId::FirstReconnaissance)
                );
                assert_eq!(state.tile_deck().tiles().first(), Some(&TileId::Core(5)));
                assert_eq!(state.figure(SOLO), Some(VILLAGE));
            },
        },
        Prepared {
            // Spec #438 : niveaux 7 et 10, la cité rouge sort de la tuile de la cité bleue.
            name: "cites-au-hasard",
            rngs: None,
            events: random_city_in_view(),
            check: |runner| {
                let state = runner.state();
                let scenario = state.scenario().expect("un scénario");
                assert_eq!(scenario.city_levels(), [7, 10]);
                let march = decide(
                    state,
                    SOLO,
                    &basic(card(March, 1)),
                    &mut GameRngs::resume(RANDOM_CITY_SEED, &runner.rng_positions()),
                )
                .expect("légale");
                let marched = march.iter().fold(state.clone(), apply);
                let explore = Action::Explore {
                    position: TilePosition::from_lattice(1, 1),
                };
                let mut rngs = GameRngs::resume(RANDOM_CITY_SEED, &runner.rng_positions());
                let explored = decide(&marched, SOLO, &explore, &mut rngs).expect("légale");
                let city = explored.iter().find_map(|event| match event {
                    Event::CityPlaced { color, level, .. } => Some((*color, *level)),
                    _ => None,
                });
                assert_eq!(city, Some((BasicColor::Red, 7)));
            },
        },
        Prepared {
            // Spec #502 : explorer montre les deux moitiés, sans orque sur la case de droite.
            name: "megapole",
            rngs: None,
            events: megapolis_in_view(),
            check: |runner| {
                let mut rngs = GameRngs::resume(0, &runner.rng_positions());
                let explore = Action::Explore {
                    position: TilePosition::from_lattice(1, 1),
                };
                let mut state = runner.state().clone();
                let play = |state: GameState, action, rngs: &mut GameRngs| {
                    let events = decide(&state, SOLO, &action, rngs).expect("légale");
                    events.iter().fold(state, apply)
                };
                for action in [basic(card(March, 1)), explore] {
                    state = play(state, action, &mut rngs);
                }
                let city = state.city(RIGHT_HALF).expect("la Mégapole").clone();
                assert_eq!((city.color, city.level), (BasicColor::Green, 5));
                assert_eq!(city.second.map(|half| half.level), Some(4));
                let hidden = view(&state, SOLO).face_down_defenders;
                assert_eq!([CITY, RIGHT_HALF].map(|hex| hidden[&hex].len()), [3, 3]);
                // S'approcher d'une case retourne les deux moitiés.
                for action in [
                    strong_crystal(card(Stamina, 1), 0),
                    basic(card(Swiftness, 1)),
                    Action::MoveHero { to: SWAMP },
                ] {
                    state = play(state, action, &mut rngs);
                }
                assert!(!state.is_face_down(CITY) && !state.is_face_down(RIGHT_HALF));
            },
        },
        Prepared {
            // Spec #502 : l'assaut des deux moitiés, dix ennemis en combat.
            name: "megapole-assaut",
            rngs: None,
            events: megapolis_assault(),
            check: |runner| {
                let state = done(runner.state(), basic(card(March, 1)));
                for to in [CITY, RIGHT_HALF] {
                    let assault = done(&state, Action::MoveHero { to });
                    let combat = done(&assault, Action::StartCombat);
                    let enemies = &combat.combat(SOLO).expect("combat").enemies;
                    assert_eq!(enemies.len(), 10);
                }
            },
        },
        Prepared {
            // Spec #502 : les achats des deux couleurs, et le passage d'une moitié à l'autre.
            name: "megapole-conquise",
            rngs: None,
            events: megapolis_taken(),
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.figure(SOLO), Some(CITY));
                assert!(legal_actions(state, SOLO).contains(&Action::Interact));
                let marched = done(state, basic(card(March, 1)));
                let across = Action::MoveHero { to: RIGHT_HALF };
                assert!(legal_actions(&marched, SOLO).contains(&across));
            },
        },
        Prepared {
            // Spec 063 et 065 : partie terminée, la fenêtre de fin s'ouvre dès le chargement.
            name: "fin-de-partie",
            rngs: None,
            events: finished_reconnaissance(),
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.game_end(), Some(GameEndReason::CityRevealed));
                assert!(legal_actions(state, SOLO).is_empty());
            },
        },
        Prepared {
            // Spec 045 : campagne 8 en 2A, figurine sur la ruine (7, −5), jeton autel bleu face
            // visible ; un cristal bleu, un jeton bleu, un dé bleu dans la Source : l'offrande.
            name: "ruines-autel",
            rngs: None,
            events: {
                let mut events = Ruins {
                    hand: vec![
                        card(March, 1),
                        card(Rage, 1),
                        card(Determination, 1),
                        card(Swiftness, 1),
                        card(Stamina, 1),
                    ],
                    ..Ruins::default()
                }
                .events();
                events.push(Event::CrystalGained {
                    player: SOLO,
                    color: BasicColor::Blue,
                });
                events.push(Event::ManaTokenGained {
                    player: SOLO,
                    color: arcanum_core::ManaColor::Basic(BasicColor::Blue),
                });
                turn_start(events)
            },
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.figure(SOLO), Some(RUINS));
                assert!(
                    legal_actions(state, SOLO)
                        .iter()
                        .any(|action| matches!(action, Action::PayAltarTribute { .. }))
                );
            },
        },
        Prepared {
            // Spec 045 : nuit, figurine sur la clairière (6, −5) voisine de la ruine (7, −5) face
            // cachée (jeton gris et violet, récompense une unité) ; un trajet vers la plaine
            // (7, −4) passe par la ruine et s'y arrête.
            name: "ruines-nuit",
            rngs: None,
            events: Ruins {
                figure: RUINS_GLADE,
                time: arcanum_core::TimeOfDay::Night,
                token: arcanum_core::RuinToken::GreyViolet,
                face_up: false,
                hand: vec![
                    card(March, 1),
                    card(March, 2),
                    card(Stamina, 1),
                    card(Swiftness, 1),
                    card(Rage, 1),
                ],
                ..Ruins::default()
            }
            .events(),
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.figure(SOLO), Some(RUINS_GLADE));
                assert!(
                    state
                        .ruins()
                        .get(&RUINS)
                        .is_some_and(|placed| !placed.face_up)
                );
            },
        },
        Prepared {
            // Spec 045, issue privée 131 : la partie s'arrête sur le choix de l'unité de la récompense,
            // sans jeton de commandement libre (renvoyer les Paysans ou renoncer).
            name: "ruines-unite",
            events: ruin_unit_reward().0,
            rngs: Some(ruin_unit_reward().1),
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.unit_choices(SOLO), 1);
                assert_eq!(
                    legal_actions(state, SOLO).last(),
                    Some(&Action::DeclineUnitReward)
                );
            },
        },
        Prepared {
            // Spec 060 : manche 1, la fenêtre du choix de la tactique ouverte.
            name: "tactiques-jour",
            rngs: None,
            events: tactics_decor(arcanum_core::TimeOfDay::Day, tactics_hand()),
            check: |runner| {
                let legal = legal_actions(runner.state(), SOLO);
                assert_eq!(legal.len(), 6);
                assert!(
                    legal
                        .iter()
                        .all(|action| matches!(action, Action::ChooseTactic { .. }))
                );
            },
        },
        Prepared {
            // Spec 060 : manche 3, Planification retirée : un trou dans la grille du choix.
            name: "tactiques-manche-3",
            rngs: None,
            events: tactics_third_round(),
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.round(), 3);
                assert!(
                    state
                        .removed_tactics()
                        .contains(&arcanum_core::Tactic::Planning)
                );
                assert!(!legal_actions(state, SOLO).contains(&Action::ChooseTactic {
                    tactic: arcanum_core::Tactic::Planning
                }));
            },
        },
        Prepared {
            // Spec 060 : manche 3, Vol de mana pris et le dé bleu posé dessus.
            name: "tactiques-de-vole",
            rngs: None,
            events: tactics_stolen_die(),
            check: |runner| {
                let state = runner.state();
                let tactic = state.tactic(SOLO).expect("Vol de mana pris");
                assert_eq!(tactic.tactic, arcanum_core::Tactic::ManaSteal);
                assert_eq!(tactic.stolen_die, Some(2));
            },
        },
        Prepared {
            // Spec 060 : manche 2, Provisions prise, deux cartes dessous ; avant le tour 2, le
            // choix de Provisions est fait.
            name: "tactiques-nuit",
            rngs: None,
            events: tactics_night(),
            check: |runner| {
                let tactic = runner.state().tactic(SOLO).expect("Provisions prise");
                assert_eq!(tactic.tactic, arcanum_core::Tactic::SparingPower);
                assert_eq!(tactic.stored_count(), 2);
            },
        },
        Prepared {
            // Issue #114 : manche de nuit, la fenêtre du choix de la tactique ouverte ; prendre
            // Préparation ouvre la fenêtre des cartes du deck.
            name: "tactiques-preparation",
            rngs: None,
            events: tactics_decor(arcanum_core::TimeOfDay::Night, tactics_hand()),
            check: |runner| {
                let state = runner.state();
                let after = done(
                    state,
                    Action::ChooseTactic {
                        tactic: arcanum_core::Tactic::Preparation,
                    },
                );
                assert!(
                    legal_actions(&after, SOLO)
                        .iter()
                        .any(|action| matches!(action, Action::PrepareCard { .. }))
                );
            },
        },
        Prepared {
            // Spec 060, Q5 : la pioche de fin de tour arrêtée, la fenêtre de Longue Nuit ouverte.
            name: "tactiques-longue-nuit",
            rngs: None,
            events: tactics_long_night(),
            check: |runner| {
                assert_eq!(
                    legal_actions(runner.state(), SOLO),
                    [Action::UseLongNight, Action::DeclineLongNight]
                );
            },
        },
        Prepared {
            // Spec 061 : la fenêtre du choix de la tactique ouverte, fantôme Goldyx ; prendre Au
            // bon moment (6) le fait jouer en premier, avant le tour 1.
            name: "fantome-premier",
            rngs: None,
            events: dummy_decor(),
            check: |runner| {
                let state = runner.state();
                let dummy = state.dummy().expect("le fantôme");
                assert_eq!(dummy.hero(), arcanum_core::Hero::Goldyx);
                assert_eq!(dummy.deck().len(), 16);
                let after = done(
                    state,
                    Action::ChooseTactic {
                        tactic: arcanum_core::Tactic::TheRightMoment,
                    },
                );
                assert_eq!(
                    after.round_order(),
                    Some(arcanum_core::RoundOrder::DummyFirst)
                );
                let dummy = after.dummy().expect("le fantôme");
                assert!(dummy.last_turn().len() >= 3);
            },
        },
        Prepared {
            // Spec 061 : deck du fantôme à 2 cartes, début du tour 1 ; finir le tour lui fait
            // retourner ses 2 cartes, finir le suivant le fait annoncer, et le dernier tour mène à
            // la manche 2, l'action avancée et le cristal gagnés.
            name: "fantome-annonce",
            rngs: None,
            events: dummy_announcing(),
            check: |runner| {
                let state = runner.state().clone();
                assert_eq!(state.dummy().expect("le fantôme").deck().len(), 2);
                let state = filler_turn(&state);
                let dummy = state.dummy().expect("le fantôme");
                assert_eq!(dummy.last_turn().len(), 2);
                assert!(!dummy.announced());
                let state = filler_turn(&state);
                assert!(state.dummy().expect("le fantôme").announced());
                let state = filler_turn(&state);
                assert_eq!(state.round(), 2);
                let dummy = state.dummy().expect("le fantôme");
                assert_eq!(dummy.deck().len(), 17);
                let crystals: u8 = [
                    BasicColor::Red,
                    BasicColor::Blue,
                    BasicColor::White,
                    BasicColor::Green,
                ]
                .into_iter()
                .map(|color| dummy.crystals(color))
                .sum();
                assert_eq!(crystals, 4);
            },
        },
        Prepared {
            // Spec #369, C6 : manche 2, Nuit, Provisions prise, des cartes dessous, le fantôme
            // ayant annoncé ; la fenêtre de Provisions du dernier tour attend.
            name: "provisions-dernier-tour",
            rngs: None,
            events: sparing_power_last_turn(),
            check: |runner| {
                let state = runner.state();
                let view = view(state, SOLO);
                assert_eq!((view.round, view.turn), (2, 6));
                assert_eq!(view.tactic.map(|tactic| tactic.stored), Some(5));
                assert!(view.dummy.is_some_and(|dummy| dummy.announced));
                let legal = legal_actions(state, SOLO);
                assert!(legal.contains(&Action::SparingPower { take: true }));
                assert!(legal.contains(&Action::SparingPower { take: false }));
            },
        },
        Prepared {
            // Spec #21 : le fantôme a joué un tour de 3 cartes ; finir le tour lui fait retourner
            // Rage, Célérité, Marche, puis Endurance et Promesse en plus (5 glissements).
            name: "fantome-tempo",
            rngs: None,
            events: dummy_tempo(),
            check: |runner| {
                let state = runner.state().clone();
                let dummy = state.dummy().expect("le fantôme");
                assert_eq!((dummy.deck().len(), dummy.last_turn().len()), (13, 3));
                let state = filler_turn(&state);
                let dummy = state.dummy().expect("le fantôme");
                let turn: Vec<_> = dummy.last_turn().iter().map(|card| card.card()).collect();
                assert_eq!(
                    turn,
                    [Rage, Swiftness, March, Stamina, Promise].map(arcanum_core::DeedCard::Basic)
                );
                assert_eq!(dummy.deck().len(), 8);
            },
        },
        Prepared {
            // Spec 061 : 1 gloire, les Rôdeurs à côté ; les vaincre et finir le tour mènent à la
            // fenêtre du niveau 2, où la compétence du fantôme apparaît dans l'offre commune ;
            // encadrée, seule la dernière action avancée se prend (spec #20, C3).
            name: "fantome-competence",
            rngs: None,
            events: dummy_skill(),
            check: |runner| {
                let state = runner.state();
                assert_eq!((state.fame(SOLO), state.level(SOLO)), (1, 1));
                assert!(!state.dummy().expect("le fantôme").skills().is_empty());
                assert!(state.common_skills().is_empty());
                let legal = legal_actions(state, SOLO);
                assert!(legal.contains(&Action::Challenge { enemy: ORCS_2 }));
            },
        },
        Prepared {
            // Issue #378 : `fantome-competence`, le fantôme ayant annoncé la fin de la manche, les
            // Rôdeurs défiés : le bandeau du dernier tour (spec #369) pendant un combat.
            name: "dernier-tour-combat",
            rngs: None,
            events: last_turn_combat(),
            check: |runner| {
                let state = runner.state();
                assert!(view(state, SOLO).dummy.is_some_and(|dummy| dummy.announced));
                assert!(state.combat(SOLO).is_some());
            },
        },
        Prepared {
            // Issue #92 : `fantome-competence` jouée jusqu'à la fenêtre du niveau 2 (spec #20) :
            // la compétence révélée, l'offre commune (C3) et « Prendre », sans combat à la main.
            name: "niveau-pair-choix",
            rngs: None,
            events: even_level_choice(),
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.level(SOLO), 2);
                assert!(!state.skill_choice(SOLO).is_empty());
                assert!(!state.common_skills().is_empty());
            },
        },
        Prepared {
            // Spec 064, C32 : la côte refusée à la tuile royaume, l'intérieur permis.
            name: "conquete-cote",
            rngs: None,
            events: conquest_coast(),
            check: |runner| {
                let state = runner.state();
                assert_eq!(
                    state.scenario().map(|scenario| scenario.id()),
                    Some(ScenarioId::SoloConquest)
                );
                assert_eq!(state.tile_deck().tiles().first(), Some(&TileId::Core(2)));
            },
        },
        Prepared {
            // Spec 064, C28 à C30 : la dernière cité à prendre, 1/2 au panneau.
            name: "conquete-derniere-cite",
            rngs: None,
            events: conquest_last_city(),
            check: |runner| {
                let state = runner.state();
                let progress = arcanum_core::conquest_progress(state).expect("la progression");
                assert_eq!((progress.conquered, progress.cities), (1, 2));
                assert_eq!(state.round(), 3);
                assert!(state.dummy().is_some());
            },
        },
        Prepared {
            // Spec 064, C30 : mission accomplie, la fenêtre de fin s'ouvre au chargement.
            name: "conquete-accomplie",
            rngs: None,
            events: conquest_won(),
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.game_end(), Some(GameEndReason::AllCitiesConquered));
                assert!(legal_actions(state, SOLO).is_empty());
            },
        },
        Prepared {
            // Spec #74 : bac à sable en cours, avec le fichier des scores de démonstration
            // (`scripts/parties/scores/scores-remplis.json`, 15 parties).
            name: "scores-remplis",
            rngs: None,
            events: arena(
                VILLAGE,
                &[
                    card(March, 1),
                    card(March, 2),
                    card(Stamina, 1),
                    card(Rage, 1),
                    card(Promise, 1),
                ],
                &[],
            ),
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.figure(SOLO), Some(VILLAGE));
                assert_eq!(state.game_end(), None);
            },
        },
        Prepared {
            // Spec #192 : trois joueurs juste après la mise en place ; bandeau de Max, qui prend
            // sa tactique le premier.
            name: "ecran-partage-debut",
            rngs: Some(three_players().1.positions()),
            events: three_players().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.turn_order().len(), 3);
                assert_eq!(view(state, LEA).current_player, Some(PlayerId(2)));
            },
        },
        Prepared {
            // Spec #192 : tactiques prises, premier tour de Léa joué ; bandeau de Sam, encarts
            // Léa, Sam, Max, figurines voisines, drapeau de Léa.
            name: "ecran-partage-tour",
            rngs: Some(shared_screen_turn().1),
            events: shared_screen_turn().0,
            check: |runner| {
                let state = runner.state();
                let lea = view(state, LEA);
                assert_eq!(lea.current_player, Some(SAM));
                assert_eq!(lea.turn_order, [LEA, SAM, PlayerId(2)]);
                let sam = view(state, SAM);
                let figure = sam.figure.expect("Sam au portail");
                assert!(lea.figure.is_some_and(|hex| hex.is_adjacent(figure)));
                assert_eq!(lea.shields.get(&Hex::new(2, -3)), Some(&LEA));
            },
        },
        Prepared {
            // Spec #192 : dernière manche, fin annoncée par Léa ; « Finir le tour » de Sam donne
            // la fenêtre de fin à deux colonnes.
            name: "ecran-partage-fin",
            rngs: Some(shared_screen_end().1),
            events: shared_screen_end().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.round(), 3);
                let sam = view(state, SAM);
                assert_eq!(sam.current_player, Some(SAM));
                assert_eq!(sam.round_announced_by, Some(LEA));
                assert_eq!(state.game_end(), None);
            },
        },
        Prepared {
            // Spec 064, C31 : dernier tour de la 6e manche, une cité conquise.
            name: "conquete-echouee",
            rngs: None,
            events: conquest_failed(),
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.round(), 6);
                assert_eq!(state.game_end(), None);
                assert!(state.dummy().is_some_and(|dummy| dummy.deck().is_empty()));
            },
        },
        Prepared {
            // Spec #193 : Conquête éclair à 4 juste après la mise en place : plateau ouvert à 4
            // colonnes, Source de 7 dés, 7 unités, Gloire 1 et Réputation +2.
            name: "conquete-eclair-depart",
            rngs: Some(blitz_four().1.positions()),
            events: blitz_four().0,
            check: |runner| {
                let state = runner.state();
                let scenario = state.scenario().expect("un scénario");
                assert_eq!(scenario.id(), ScenarioId::BlitzConquest);
                assert_eq!(
                    scenario.shape(),
                    arcanum_core::MapShape::Open(arcanum_core::Columns::Four)
                );
                // La tuile de départ et trois tuiles de campagne (MKUE p. 14).
                assert_eq!(state.map().tiles().count(), 4);
                assert_eq!(state.source().len(), 7);
                let units = state
                    .offer(arcanum_core::Offer::Units)
                    .iter()
                    .filter(|card| matches!(card, arcanum_core::CommonCard::Unit(_)))
                    .count();
                assert_eq!(units, 7);
                for player in state.turn_order() {
                    assert_eq!(state.fame(*player), 1);
                    assert_eq!(state.reputation(*player), arcanum_core::Reputation::new(2));
                }
            },
        },
        Prepared {
            // Spec #193 : Sam peut entrer dans la cité conquise où se tient Léa.
            name: "conquete-cite-partagee",
            rngs: Some(shared_city_visit().1),
            events: shared_city_visit().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.round(), 3);
                assert_eq!(view(state, LEA).current_player, Some(SAM));
                assert_eq!(state.figure(LEA), Some(CITY));
                assert_eq!(state.figure(SAM), Some(NEAR_CITY));
                assert!(state.cities()[&CITY].is_conquered());
                let march = basic(card(March, 1));
                let marched = decide(state, SAM, &march, &mut GameRngs::new(0))
                    .expect("Marche jouable")
                    .iter()
                    .fold(state.clone(), apply);
                assert!(
                    legal_actions(&marched, SAM).contains(&Action::MoveHero { to: CITY }),
                    "Sam entre dans la cité"
                );
            },
        },
        Prepared {
            // Spec #193 : la dernière cité de Conquête éclair ; la victoire donne 1 Gloire de
            // ligne et le bandeau du dernier tour.
            name: "conquete-eclair-derniere-cite",
            rngs: Some(blitz_last_city().1),
            events: blitz_last_city().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.fame(LEA), 13);
                assert_eq!(state.pending_level(LEA), None);
                assert_eq!(view(state, LEA).current_player, Some(LEA));
                let progress = arcanum_core::conquest_progress(state).expect("la progression");
                assert_eq!((progress.conquered, progress.cities), (1, 2));
                // La victoire, posée, franchit la ligne 15 : la Gloire de ligne qu'elle donne en
                // jouant se vérifie à l'œil (règle testée dans arcanum-core, spec #193 C6).
                let (won, _) = blitz_last_city_won();
                assert!(won.fame(LEA) >= 15, "{}", won.fame(LEA));
                assert_eq!(won.last_turn(), arcanum_core::LastTurn::Next);
            },
        },
        Prepared {
            // Spec #439 (C32, C34, C35) : dernier tour de Léa avant la fermeture, sur le portail.
            name: "portail-qui-se-ferme",
            rngs: Some(portal_closing().1),
            events: portal_closing().0,
            check: |runner| {
                let state = runner.state();
                let lea = view(state, LEA);
                assert_eq!((lea.current_player, lea.round), (Some(LEA), 1));
                assert_eq!(lea.round_announced_by, Some(ZOE));
                assert_eq!(lea.portal(), Some(arcanum_core::PortalState::Open));
                assert_eq!(state.figure(LEA), Some(Hex::ORIGIN));
                assert_eq!(state.figure(SAM), Some(Hex::ORIGIN));
                assert_eq!(state.figure(ZOE), Some(DUEL_PLAIN));
            },
        },
        Prepared {
            // Spec #439 (C30, C33, C37) : dernière Nuit, Léa peut attaquer Sam sur le portail.
            name: "portail-dispute",
            rngs: Some(portal_contested().1),
            events: portal_contested().0,
            check: |runner| {
                let state = runner.state();
                let lea = view(state, LEA);
                assert_eq!((lea.current_player, lea.round), (Some(LEA), 4));
                assert_eq!(lea.round_announced_by, None);
                assert_eq!(lea.portal(), Some(arcanum_core::PortalState::Held(SAM)));
                let marched = decide(state, LEA, &basic(card(March, 1)), &mut GameRngs::new(0))
                    .expect("Marche jouable")
                    .iter()
                    .fold(state.clone(), apply);
                assert!(
                    legal_actions(&marched, LEA).contains(&Action::MoveHero { to: Hex::ORIGIN })
                );
            },
        },
        Prepared {
            // Spec #439 (C37, C38) : dernier tour de Léa, à une case du portail libre.
            name: "portail-vide",
            rngs: Some(portal_empty().1),
            events: portal_empty().0,
            check: |runner| {
                let state = runner.state();
                let lea = view(state, LEA);
                assert_eq!((lea.current_player, lea.round), (Some(LEA), 4));
                assert_eq!(lea.round_announced_by, Some(SAM));
                assert_eq!(lea.portal(), Some(arcanum_core::PortalState::Free));
                assert_eq!(state.figure(LEA), Some(DUEL_PLAIN));
            },
        },
        Prepared {
            // Spec #194 (C35) : « Attaquer Sam » une fois Léa sur sa case.
            name: "duel-attaque",
            rngs: Some(duel_attack().1),
            events: duel_attack().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(view(state, LEA).current_player, Some(LEA));
                assert_eq!(state.figure(SAM), Some(DUEL_PLAIN));
                let marched = decide(state, LEA, &basic(card(March, 1)), &mut GameRngs::new(0))
                    .expect("Marche jouable")
                    .iter()
                    .fold(state.clone(), apply);
                assert!(
                    legal_actions(&marched, LEA).contains(&Action::MoveHero { to: DUEL_PLAIN })
                );
            },
        },
        Prepared {
            // Spec #194 (C37, C38, C39) : Sam attaque à distance, Léa pare à moitié.
            name: "duel-distance",
            rngs: Some(duel_ranged().1),
            events: duel_ranged().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(view(state, LEA).current_player, Some(SAM));
                let duel = state.duel().expect("combat entre joueurs");
                assert_eq!(duel.phase, arcanum_core::DuelPhase::Ranged);
                assert!(state.round_order_flipped(SAM));
            },
        },
        Prepared {
            // Spec #194 (C39, C41) : Léa assigne 8 dégâts en mêlée.
            name: "duel-melee",
            rngs: Some(duel_melee().1),
            events: duel_melee().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(view(state, LEA).current_player, Some(LEA));
                let duel = state.duel().expect("combat entre joueurs");
                assert_eq!(duel.phase, arcanum_core::DuelPhase::Melee);
                assert_eq!(duel.damage, 8);
            },
        },
        Prepared {
            // Spec #252 (C4, C23, C25) : Sam vient de passer en mêlée ; la passe de Léa finit nul.
            name: "duel-nul",
            rngs: Some(duel_draw().1),
            events: duel_draw().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(view(state, LEA).current_player, Some(LEA));
                let duel = state.duel().expect("combat entre joueurs");
                assert_eq!(duel.phase, arcanum_core::DuelPhase::Melee);
                assert!(legal_actions(state, LEA).contains(&Action::PassDuelAttack));
            },
        },
        Prepared {
            // Spec #228 (C28, C29, C31) : en mêlée, Léa vise les unités de Sam.
            name: "duel-effets-unites",
            rngs: Some(duel_unit_effects().1),
            events: duel_unit_effects().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(view(state, LEA).current_player, Some(LEA));
                let duel = state.duel().expect("combat entre joueurs");
                assert_eq!(duel.phase, arcanum_core::DuelPhase::Melee);
                assert!(
                    legal_actions(state, LEA)
                        .iter()
                        .any(|action| matches!(action, Action::OnDuelUnits { .. }))
                );
            },
        },
        Prepared {
            // Spec #228 (C29, C30) : Léa pare l'attaque de Sam et de ses Arbalétriers.
            name: "duel-annuler-unite",
            rngs: Some(duel_cancel_unit().1),
            events: duel_cancel_unit().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(view(state, LEA).current_player, Some(LEA));
                let duel = state.duel().expect("combat entre joueurs");
                assert_eq!(duel.contributions.len(), 1);
                assert!(
                    legal_actions(state, LEA)
                        .iter()
                        .any(|action| matches!(action, Action::OnDuelUnits { .. }))
                );
            },
        },
        Prepared {
            // Spec #194 (C40) : contre Sam dans sa forteresse, le siège seul.
            name: "duel-forteresse",
            rngs: Some(duel_keep().1),
            events: duel_keep().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(view(state, LEA).current_player, Some(LEA));
                let duel = view(state, LEA).duel.expect("combat entre joueurs");
                assert!(duel.siege_only);
            },
        },
        Prepared {
            // Spec #198 : Coopération totale à 3 juste après la mise en place ; le fantôme
            // Norowas a tiré sa tactique, Max choisit le premier.
            name: "cooperation-depart",
            rngs: Some(cooperation_three().1.positions()),
            events: cooperation_three().0,
            check: |runner| {
                let state = runner.state();
                let dummy = state.dummy().expect("le fantôme");
                assert_eq!(dummy.hero(), arcanum_core::Hero::Norowas);
                assert!(dummy.tactic().is_some());
                assert_eq!(view(state, LEA).current_player, Some(MAX));
                assert_eq!(
                    state.scenario().map(|scenario| scenario.id()),
                    Some(ScenarioId::FullCooperation)
                );
            },
        },
        Prepared {
            // Spec #198 (C8) : ordre Léa, Max, fantôme, Sam ; au tour de Max.
            name: "cooperation-ordre",
            rngs: Some(cooperation_order().1),
            events: cooperation_order().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(view(state, LEA).current_player, Some(MAX));
                assert_eq!(
                    state.turn_seats(),
                    [
                        arcanum_core::TurnSeat::Player(LEA),
                        arcanum_core::TurnSeat::Player(MAX),
                        arcanum_core::TurnSeat::Dummy,
                        arcanum_core::TurnSeat::Player(SAM),
                    ]
                );
            },
        },
        Prepared {
            // Spec #267 (C16, C17) : Léa pose le Rituel de guérison, Max le rend.
            name: "cooperation-competences",
            rngs: Some(cooperation_skills().1),
            events: cooperation_skills().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(view(state, LEA).current_player, Some(LEA));
                assert_eq!(state.skills(LEA).len(), 1);
                assert_eq!(state.skills(MAX).len(), 1);
            },
        },
        Prepared {
            // Spec #198 (C15, C37) : le fantôme a annoncé ; dernier tour de Sam, dont la fin
            // ouvre le retrait de tactique.
            name: "cooperation-retrait",
            rngs: Some(cooperation_removal().1),
            events: cooperation_removal().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(state.round(), 1);
                assert!(state.dummy().is_some_and(|dummy| dummy.announced()));
                assert_eq!(view(state, LEA).current_player, Some(SAM));
                assert!(state.team_removal().is_empty());
            },
        },
        Prepared {
            // Spec #198 (C22) : la dernière cité de la Coopération totale à 2 ; sa conquête
            // donne les derniers tours sans le fantôme, puis le score d'équipe.
            name: "cooperation-fin",
            rngs: Some(cooperation_last_city().1),
            events: cooperation_last_city().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(view(state, LEA).current_player, Some(LEA));
                let progress = arcanum_core::conquest_progress(state).expect("la progression");
                assert_eq!((progress.conquered, progress.cities), (2, 3));
                let march = basic(card(March, 1));
                let marched = decide(state, LEA, &march, &mut GameRngs::new(0))
                    .expect("Marche jouable")
                    .iter()
                    .fold(state.clone(), apply);
                assert!(legal_actions(&marched, LEA).contains(&Action::MoveHero { to: CITY }));
            },
        },
        Prepared {
            // Spec #197 (C31 à C35) : au tour de Max, voisin de la cité comme Sam et Léa.
            name: "assaut-cooperatif-proposition",
            rngs: Some(cooperative_proposal().1),
            events: cooperative_proposal().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(view(state, LEA).current_player, Some(MAX));
                let offers = view(state, MAX).cooperative_assault_offers;
                let offer = offers.first().expect("l'offre de Max");
                assert_eq!((offer.defenders, &offer.partners[..]), (3, &[SAM, LEA][..]));
            },
        },
        Prepared {
            // Spec #274 (C5, C16) : Conquête éclair avec l'option, au tour de Léa, voisine de la
            // cité comme Sam.
            name: "assaut-cooperatif-conquete-eclair",
            rngs: Some(competitive_cooperative().1),
            events: competitive_cooperative().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(view(state, LEA).current_player, Some(LEA));
                let offers = view(state, LEA).cooperative_assault_offers;
                let offer = offers.first().expect("l'offre de Léa");
                assert_eq!((offer.defenders, &offer.partners[..]), (3, &[SAM][..]));
                assert!(
                    state
                        .scenario()
                        .is_some_and(|scenario| scenario.cooperative_assault_allowed())
                );
            },
        },
        Prepared {
            // Spec #273 (C1, C19) : au tour de Léa, à deux cases de la cité, prête à lancer Attaque
            // souterraine.
            name: "assaut-cooperatif-de-loin",
            rngs: Some(cooperative_from_afar().1.positions()),
            events: cooperative_from_afar().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(view(state, LEA).current_player, Some(LEA));
                let offers = view(state, LEA).cooperative_assault_offers;
                let offer = offers.first().expect("l'offre de Léa");
                assert!(offer.by_spell);
                assert_eq!((offer.defenders, &offer.partners[..]), (3, &[SAM][..]));
            },
        },
        Prepared {
            // Spec #197 (C36 à C38) : l'assaut accepté, au tour de Léa d'entrer.
            name: "assaut-cooperatif-combats",
            rngs: Some(cooperative_accepted().1.positions()),
            events: cooperative_accepted().0,
            check: |runner| {
                let state = runner.state();
                let assault = state.cooperative_assault().expect("l'assaut coopératif");
                assert_eq!(assault.current_participant(), Some(LEA));
                assert_eq!(assault.enemies_of(LEA).len(), 2);
                assert!(legal_actions(state, LEA).contains(&Action::GiveUpCooperativeAssault));
            },
        },
        Prepared {
            // Spec #197 (C21) : la part de Léa vaincue, au tour de Sam, trop faible pour la
            // sienne : retraite des deux.
            name: "assaut-cooperatif-echec",
            rngs: Some(cooperative_sam_to_attack().1.positions()),
            events: cooperative_sam_to_attack().0,
            check: |runner| {
                let state = runner.state();
                let assault = state.cooperative_assault().expect("l'assaut coopératif");
                assert_eq!(assault.current_participant(), Some(SAM));
                assert_eq!(state.figure(LEA), Some(CITY));
            },
        },
        Prepared {
            // Spec #197 (C19, C24) : Sam a vaincu sa part ; finir le combat conquiert la cité.
            name: "assaut-cooperatif-conquete",
            rngs: Some(cooperative_conquest().1),
            events: cooperative_conquest().0,
            check: |runner| {
                let state = runner.state();
                assert!(state.combat(SAM).is_some());
                assert!(legal_actions(state, SAM).contains(&Action::EndCombat));
            },
        },
        Prepared {
            // Spec #200 : au tour de Léa ; « Finir le tour » donne le tour de l'ordinateur.
            name: "ordinateur-solo",
            rngs: Some(ai_solo().1),
            events: ai_solo().0,
            check: |runner| {
                let state = runner.state();
                let lea = view(state, LEA);
                assert_eq!(lea.current_player, Some(LEA));
                assert_eq!(
                    lea.seats[1],
                    arcanum_core::SeatKind::Ai(arcanum_core::AiLevel::Random)
                );
            },
        },
        Prepared {
            // Spec #201 : comme `ordinateur-solo`, l'ordinateur au niveau Normal.
            name: "ordinateur-normal",
            rngs: Some(ai_leveled(arcanum_core::AiLevel::Normal).1),
            events: ai_leveled(arcanum_core::AiLevel::Normal).0,
            check: |runner| {
                let state = runner.state();
                let lea = view(state, LEA);
                assert_eq!(lea.current_player, Some(LEA));
                assert_eq!(
                    lea.seats[1],
                    arcanum_core::SeatKind::Ai(arcanum_core::AiLevel::Normal)
                );
            },
        },
        Prepared {
            // Spec #303 : de même, au niveau Difficile.
            name: "ordinateur-difficile",
            rngs: Some(ai_leveled(arcanum_core::AiLevel::Hard).1),
            events: ai_leveled(arcanum_core::AiLevel::Hard).0,
            check: |runner| {
                let state = runner.state();
                let lea = view(state, LEA);
                assert_eq!(lea.current_player, Some(LEA));
                assert_eq!(
                    lea.seats[1],
                    arcanum_core::SeatKind::Ai(arcanum_core::AiLevel::Hard)
                );
            },
        },
        Prepared {
            // Spec #200 (C16) : l'ordinateur a deux unités et une compétence.
            name: "ordinateur-unites",
            rngs: Some(ai_units().1),
            events: ai_units().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(view(state, LEA).current_player, Some(LEA));
                assert_eq!(state.units(SAM).len(), 2);
                assert_eq!(state.skills(SAM).len(), 1);
            },
        },
        Prepared {
            // Spec #200 (C13) : au tour de Sam, l'ordinateur ensuite.
            name: "ordinateur-deux-humains",
            rngs: Some(ai_two_humans().1),
            events: ai_two_humans().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(view(state, LEA).current_player, Some(SAM));
                assert_eq!(state.turn_order()[2], PlayerId(2));
            },
        },
        Prepared {
            // Spec #200 (C23) : « Attaquer Ordinateur 2 » une fois Léa sur sa case.
            name: "ordinateur-duel",
            rngs: Some(ai_duel().1),
            events: ai_duel().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(view(state, LEA).current_player, Some(LEA));
                assert_eq!(state.figure(SAM), Some(DUEL_PLAIN));
            },
        },
        Prepared {
            // Spec #206 (C58 à C60, C64) : le Rituel de souffrance, Mana imposé, Source gelée.
            name: "competition-competences",
            rngs: Some(rival_skills().1),
            events: rival_skills().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(view(state, LEA).current_player, Some(LEA));
                assert_eq!(state.skills(LEA).len(), 2);
                assert_eq!(state.skills(SAM).len(), 1);
                assert!(legal_actions(state, LEA).iter().any(|action| matches!(
                    action,
                    Action::UseSkill {
                        skill: arcanum_core::Skill::HealingRitual,
                        target: Some(arcanum_core::SkillTarget::Player(SAM)),
                        ..
                    }
                )));
            },
        },
        Prepared {
            // Spec #206 (C58) : Danse de la pluie à côté d'une cité.
            name: "competition-meteo",
            rngs: Some(rival_weather().1),
            events: rival_weather().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(view(state, LEA).current_player, Some(LEA));
                assert_eq!(state.figure(LEA), Some(COOP_SAM_HEX));
                assert_eq!(state.figure(SAM), Some(NEAR_CITY));
            },
        },
        Prepared {
            // Spec #206 (C61, C62) : Vol d'esprit et Fuite de mana, à trois humains, de nuit.
            name: "competition-sorts",
            rngs: Some(rival_spells().1),
            events: rival_spells().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(view(state, LEA).current_player, Some(LEA));
                for spell in [
                    arcanum_core::Spell::MindRead,
                    arcanum_core::Spell::ManaMeltdown,
                ] {
                    assert!(legal_actions(state, LEA).iter().any(|action| matches!(
                        action,
                        Action::PlayCard { card, .. } if *card == spell_card(spell)
                    )));
                }
            },
        },
        Prepared {
            // Spec #206 (C62, C63) : Flux d'énergie contre deux ordinateurs, une Blessure subie.
            name: "competition-energie",
            rngs: Some(rival_energy().1),
            events: rival_energy().0,
            check: |runner| {
                let state = runner.state();
                assert_eq!(view(state, LEA).current_player, Some(LEA));
                assert_eq!(state.suffered(LEA).len(), 1);
                assert!(legal_actions(state, LEA).iter().any(|action| matches!(
                    action,
                    Action::PlayCard { card, .. }
                        if *card == spell_card(arcanum_core::Spell::EnergyFlow)
                )));
            },
        },
    ]
}

fn parties_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("scripts")
        .join("parties")
}

fn runner_of(events: &[Event], rngs: Option<RngPositions>) -> GameRunner {
    let mut log = EventLog::default();
    // Une seule décision, la mise en place, comme une partie neuve.
    for event in events {
        log.push(0, event.clone());
    }
    GameRunner::resume(log, rngs.unwrap_or_else(|| sandbox_setup().2), Vec::new())
        .unwrap_or_else(|error| panic!("partie préparée invalide : {error}"))
}

/// Le fichier tel que `save` l'écrit.
fn expected_file(game: &SaveGame, name: &str) -> String {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let path = save(dir.path(), name, game).expect("écriture de la sauvegarde");
    fs::read_to_string(path).expect("relecture de la sauvegarde")
}

const HINT: &str = "partie préparée périmée : régénérer avec \
ARCANUM_REGENERER_DOCS=1 cargo test -p arcanum-persistance --test parties_preparees match";

#[test]
fn prepared_games_match_their_construction() {
    let dir = parties_dir();
    let regenerate = std::env::var_os("ARCANUM_REGENERER_DOCS").is_some();
    for party in prepared() {
        let game = SaveGame::from_runner(&runner_of(&party.events, party.rngs), SAVED_AT)
            .expect("partie commencée");
        let expected = expected_file(&game, party.name);
        let path = dir.join(format!("{}.json", party.name));
        if regenerate {
            fs::create_dir_all(&dir).expect("dossier scripts/parties");
            fs::write(&path, &expected).expect("écriture de la partie préparée");
            continue;
        }
        let found = fs::read_to_string(&path)
            .unwrap_or_else(|_| panic!("{} absent : {HINT}", path.display()));
        assert!(found == expected, "{} : {HINT}", path.display());
    }
}

#[test]
fn prepared_games_load_in_their_situation() {
    for party in prepared() {
        let path = parties_dir().join(format!("{}.json", party.name));
        let runner = load(&path)
            .unwrap_or_else(|error| panic!("{} : {error}", path.display()))
            .resume(Vec::new())
            .unwrap_or_else(|error| panic!("{} : {error}", path.display()));
        (party.check)(&runner);
    }
}

#[test]
fn every_prepared_game_is_listed_in_the_manual_check_page() {
    let page = fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("docs")
            .join("verification-manuelle.md"),
    )
    .expect("docs/verification-manuelle.md existe");
    for party in prepared() {
        assert!(
            page.contains(&format!("| `{}` |", party.name)),
            "{} absente du tableau de docs/verification-manuelle.md",
            party.name
        );
    }
}

/// Issue privée 296 : une partie préparée commence au début d'un tour, sans fait « Ce tour » ni
/// niveau gagné venus de sa construction (cristaux, unités, gloire et niveau posés d'avance). Seule la
/// conquête ou la victoire posée « ce tour » (récompenses ou niveau de fin de tour) ouvre les faits
/// du tour, suivie de ce que le tour joué a produit (ou l'assaut d'une forteresse, spec #194) ; seule la fenêtre du niveau pair, ouverte par
/// la fin du tour jouée, vient avec ses niveaux gagnés (issue #92).
#[test]
fn prepared_games_start_without_turn_facts_nor_gained_levels() {
    let mut wrong = Vec::new();
    for party in prepared() {
        let runner = runner_of(&party.events, party.rngs);
        let state = runner.state();
        let facts = state.turn_facts(SOLO);
        // Spec #194 : l'assaut joué de la forteresse d'un autre (`duel-forteresse`) ouvre aussi
        // les faits du tour, par sa Réputation −1.
        let posed = !matches!(
            facts.first(),
            None | Some(
                TurnFact::SiteConquered { .. }
                    | TurnFact::EnemiesDefeated { .. }
                    | TurnFact::ReputationChanged { .. }
            )
        );
        let levels = !state.levels_gained(SOLO).is_empty() && state.skill_choice(SOLO).is_empty();
        if posed || levels {
            wrong.push(format!(
                "{} (faits du tour {facts:?}, niveaux gagnés {:?})",
                party.name,
                state.levels_gained(SOLO)
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// Spec #273 (C16) — Sauvegardée entre l'accord et le sort : même état, le sort toujours lançable.
#[test]
fn remote_assault_save() {
    let (mut events, mut rngs) = cooperative_from_afar();
    let shares = vec![(LEA, 2), (SAM, 1)];
    let proposal = Action::ProposeCooperativeAssault { city: CITY, shares };
    let accept = Action::AnswerCooperativeAssault { accept: true };
    cooperative_act(&mut events, &mut rngs, proposal);
    cooperative_act(&mut events, &mut rngs, accept);
    let runner = runner_of(&events, Some(rngs.positions()));
    let game = SaveGame::from_runner(&runner, SAVED_AT).expect("partie commencée");
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let path = save(dir.path(), "partie", &game).expect("sauvegarde écrite");
    let loaded = load(&path).expect("sauvegarde lue");
    let reloaded = loaded.resume(Vec::new()).expect("partie reprise");
    assert_eq!(reloaded.state(), runner.state());
    assert!(view(reloaded.state(), SAM).cooperative_by_spell);
    let legal = legal_actions(reloaded.state(), LEA);
    assert!(legal.iter().any(|action| matches!(action,
        Action::PlayCard { play: arcanum_core::CardPlay::Cast { targets, .. }, .. }
            if targets.destination == Some(CITY))));
}

/// Un joueur d'une partie à plusieurs de démonstration ; `counts` : sorts, actions avancées,
/// artefacts, cristaux, niveaux d'unités, Boucliers, Boucliers d'aventure, Blessures.
fn demo_player(
    player: u8,
    (name, hero, ai): (&str, arcanum_core::Hero, Option<arcanum_core::AiLevel>),
    (rank, total): (u32, i64),
    fame: u32,
    counts: [u32; 8],
) -> ScoreRecordPlayer {
    let [
        spells,
        advanced_actions,
        artifacts,
        crystals,
        unit_levels,
        shields,
        adventure_shields,
        wounds,
    ] = counts;
    ScoreRecordPlayer {
        name: name.to_owned(),
        hero,
        rank,
        total,
        score: arcanum_core::FinalScore {
            fame,
            crystals,
            wounds,
            advanced_actions,
            spells,
            unit_levels,
            artifacts,
            shields,
            adventure_shields,
            conquest: None,
            cities: None,
        },
        player: Some(PlayerId(player)),
        ai,
        titles: Vec::new(),
        city_title: None,
        portal: None,
    }
}

/// Spec #307 : les parties R (Première reconnaissance), E (Conquête éclair) et T (Coopération
/// totale) de la spec, avec leur décompte complet.
fn demo_multiplayer_scores() -> Vec<ScoreRecord> {
    use arcanum_core::{
        Achievement::*, AiLevel, CityPoints, ConquestScore, Hero::*, TeamAchievement, TeamScore,
    };
    let game = |id: &str, ended_at: &str, scenario, played_seconds, players| ScoreRecord {
        game_id: GameId(id.to_owned()),
        ended_at: ended_at.to_owned(),
        scenario,
        played_seconds,
        dummy_hero: None,
        outcome: None,
        team: None,
        city_level: None,
        random_cities: false,
        megapolis: None,
        epic_version: false,
        players,
    };
    let lea = ("Léa", Arythea, None);
    let max = ("Max", Goldyx, None);
    let ai = |hero, level| ("", hero, Some(level));

    let reconnaissance = game(
        "demo-12",
        "2026-12-19T21:10:00+01:00",
        ScenarioId::FirstReconnaissance,
        5200,
        vec![
            ScoreRecordPlayer {
                titles: vec![(Knowledge, 3), (Adventurer, 3)],
                ..demo_player(0, lea, (1, 68), 38, [2, 3, 1, 4, 5, 3, 2, 1])
            },
            ScoreRecordPlayer {
                titles: vec![(Leader, 3), (Conqueror, 3), (Beating, -3)],
                ..demo_player(
                    1,
                    ai(Tovak, AiLevel::Easy),
                    (2, 49),
                    31,
                    [1, 1, 0, 2, 7, 4, 1, 3],
                )
            },
        ],
    );

    let mut blitz = game(
        "demo-13",
        "2026-12-20T17:42:00+01:00",
        ScenarioId::BlitzConquest,
        11400,
        vec![
            ScoreRecordPlayer {
                titles: vec![(Knowledge, 3)],
                ..demo_player(0, lea, (2, 91), 52, [2, 4, 1, 3, 8, 4, 1, 2])
            },
            ScoreRecordPlayer {
                titles: vec![(Loot, 3), (Adventurer, 3)],
                ..demo_player(1, max, (3, 88), 47, [3, 2, 2, 6, 6, 2, 3, 0])
            },
            ScoreRecordPlayer {
                titles: vec![(Leader, 3), (Conqueror, 3), (Beating, -3)],
                city_title: Some(5),
                ..demo_player(
                    2,
                    ai(Tovak, AiLevel::Normal),
                    (1, 95),
                    61,
                    [1, 3, 0, 1, 10, 5, 1, 4],
                )
            },
            demo_player(
                3,
                ai(Norowas, AiLevel::Easy),
                (4, 51),
                35,
                [1, 2, 1, 2, 5, 1, 2, 1],
            ),
        ],
    );
    blitz.outcome = Some(Outcome::Accomplished);
    for (line, (leader, contributor)) in
        blitz
            .players
            .iter_mut()
            .zip([(1, 1), (0, 1), (1, 0), (0, 0)])
    {
        line.score.cities = Some(CityPoints {
            leader,
            contributor,
        });
    }

    let mut cooperation = game(
        "demo-14",
        "2026-12-21T22:05:00+01:00",
        ScenarioId::FullCooperation,
        13100,
        vec![
            demo_player(0, lea, (1, 156), 55, [2, 3, 1, 4, 6, 3, 2, 1]),
            demo_player(
                1,
                ai(Goldyx, AiLevel::Normal),
                (1, 156),
                49,
                [3, 2, 2, 2, 8, 4, 1, 2],
            ),
        ],
    );
    cooperation.dummy_hero = Some(Norowas);
    cooperation.outcome = Some(Outcome::Accomplished);
    cooperation.team = Some(TeamScore {
        base_fame: 49,
        base_player: PlayerId(1),
        achievements: [
            (Knowledge, 8, 1),
            (Loot, 5, 1),
            (Leader, 8, 1),
            (Conqueror, 8, 1),
            (Adventurer, 4, 0),
            (Beating, -4, 1),
        ]
        .map(|(achievement, points, player)| TeamAchievement {
            achievement,
            points,
            player: PlayerId(player),
        })
        .to_vec(),
        conquest: ConquestScore {
            conquered: 2,
            cities: 2,
            unplayed_rounds: 1,
            dummy_deck: 3,
            round_announced: true,
            all_conquered: true,
            everyone_leader: Some(true),
        },
        total: 156,
        success: true,
    });
    vec![reconnaissance, blitz, cooperation]
}

/// Specs #74 et #307 : le fichier des scores de `scores-remplis`, 15 parties (12 en solo : deux
/// scénarios, quatre héros, avec et sans fantôme, accomplies et échouées ; trois à plusieurs),
/// posé par `verif-manuelle.sh charger`.
fn demo_scores() -> Vec<ScoreRecord> {
    use arcanum_core::{ConquestScore, FinalScore, Hero};
    let heroes = [Hero::Arythea, Hero::Goldyx, Hero::Norowas, Hero::Tovak];
    (0..12u32)
        .map(|i| {
            let conquest_game = i % 3 != 2;
            let accomplished = i % 3 == 0;
            let hero = heroes[(i % 4) as usize];
            let dummy = (i % 4 != 1).then(|| heroes[((i + 1) % 4) as usize]);
            let conquest = conquest_game.then_some(ConquestScore {
                conquered: if accomplished { 2 } else { 1 },
                cities: 2,
                unplayed_rounds: if accomplished { i % 3 + 1 } else { 0 },
                dummy_deck: i % 5,
                round_announced: i % 2 == 0,
                all_conquered: accomplished,
                everyone_leader: None,
            });
            let score = FinalScore {
                fame: 40 + 13 * i,
                crystals: i % 6,
                wounds: i % 4,
                advanced_actions: 1 + i % 3,
                spells: i % 2,
                unit_levels: 2 + i % 5,
                artifacts: i % 2,
                shields: 1 + i % 3,
                adventure_shields: i % 3,
                conquest,
                cities: None,
            };
            ScoreRecord {
                game_id: GameId(format!("demo-{i:02}")),
                // Du plus ancien (2025) au plus récent (fin novembre 2026).
                ended_at: format!(
                    "{}-{:02}-{:02}T{:02}:{:02}:00+01:00",
                    if i < 3 { 2025 } else { 2026 },
                    1 + i - if i < 3 { 0 } else { 3 },
                    1 + (i * 7) % 27,
                    14 + i % 8,
                    (i * 11) % 60,
                ),
                scenario: if conquest_game {
                    ScenarioId::SoloConquest
                } else {
                    ScenarioId::FirstReconnaissance
                },
                played_seconds: 600 + u64::from(i) * 1450,
                dummy_hero: dummy,
                outcome: conquest_game.then_some(if accomplished {
                    Outcome::Accomplished
                } else {
                    Outcome::Failed
                }),
                team: None,
                // Spec #438 : la dernière Conquête accomplie, contre des cités renforcées ; spec #502 :
                // la seconde est une Mégapole.
                city_level: (i == 9).then(|| CityLevelRecord {
                    change: 2,
                    levels: vec![7],
                }),
                random_cities: i == 9,
                megapolis: (i == 9).then_some(10),
                epic_version: false,
                players: vec![ScoreRecordPlayer {
                    name: String::new(),
                    hero,
                    rank: 1,
                    total: score.total(),
                    score,
                    player: None,
                    ai: None,
                    titles: Vec::new(),
                    city_title: None,
                    portal: None,
                }],
            }
        })
        .chain(demo_multiplayer_scores())
        .collect()
}

#[test]
fn demo_scores_file_matches_its_construction() {
    // Spec #74 : écrit par `scores::append`, comme le jeu.
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let written = dir.path().join("scores.json");
    for record in demo_scores() {
        scores::append(&written, &record).expect("partie inscrite");
    }
    let expected = fs::read_to_string(&written).expect("relecture");
    let path = parties_dir().join("scores").join("scores-remplis.json");
    if std::env::var_os("ARCANUM_REGENERER_DOCS").is_some() {
        fs::create_dir_all(path.parent().expect("dossier")).expect("dossier des scores");
        fs::write(&path, &expected).expect("écriture du fichier des scores");
        return;
    }
    let found =
        fs::read_to_string(&path).unwrap_or_else(|_| panic!("{} absent : {HINT}", path.display()));
    assert!(found == expected, "{} : {HINT}", path.display());
    let table = scores::load(&path).expect("fichier lisible");
    assert_eq!(table.games.len(), 15);
    assert!(table.unreadable.is_empty());
}
