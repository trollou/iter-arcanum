use std::collections::BTreeMap;

use rand::RngExt;
use rand::seq::{IndexedRandom, SliceRandom};

use crate::combat::{
    Combat, Moment, PlayMoment, apply_defeat, apply_destroyed, apply_dismiss, apply_knock_out,
    apply_paralysis, apply_poison, apply_summon, apply_unit_damage, apply_unit_destroyed,
    apply_wounds, assign_actions, assign_damage_events, attack_targets, block_targets,
    conversion_actions, engaging_actions, fear_holds_summons, influence_conversion,
    is_playable_now, moment, move_conversion, movement_over, next_phase_events, phase_actions,
    rampaging_reputation, release_summons_events, resolve_attack, resolve_block,
    sideways_in_combat, spell_enemy_targets, target_actions, unit_enemy_targets,
};
use crate::exploration::revealable_removed;

use crate::offer::common_deck_cards;
use crate::state::PlayerState;
use crate::turn_fact::turn_fact;
use crate::{
    Action, ActionError, Artifact, ArtifactChoices, AttackKind, BasicColor, BasicEffect,
    BoostTarget, CardId, CardPlay, Cost, DeedDeck, DieSetting, Direction, Effect, Element,
    EnemyColor, EnemyToken, Event, Feature, GameConfig, GameContent, GameEndReason, GameRngs,
    GameState, HealingTarget, Hex, Interaction, Inventory, LastTurn, MAX_LEVEL, ManaColor,
    ManaPayment, MoveCost, PlayedCard, PlayerId, RngUsage, Route, STARTING_HAND_LIMIT, ScenarioEnd,
    SidewaysEffect, Site, TileDeck, TileId, TilePosition, TimeOfDay, level_token, mine_color,
    move_cost, provoked, roll_die, roll_source, source_size, tile,
};
use crate::{
    CardDefinition, CardDestination, CastTargets, DeedCard, DestroyedFrom, EnemyModifierKind,
    ManaChoice, MaximalEffect, Meditation, Modifier, ModifierDuration, ModifierKind,
    ModifierSource, Repetition, is_safe_space,
};
use crate::{
    CenterAdvantage, OwnedSkill, PolarSource, Skill, SkillEffect, SkillMana, SkillState,
    SkillTarget, SkillUsage,
};
use crate::{CityRule, DummyHeroChoice, DummyRule, Hero, Tactic, TacticRemoval, TacticRule};
use crate::{
    CommonCard, CommonDeck, EXPLORE_COST, LevelReward, Offer, OwnedUnit, PlacedRuin, Placement,
    RecruitSite, RuinReward, RuinToken, Scenario, UnitCard, WoundPile, free_positions_touching,
    next_tile, placement,
};

mod apply;
mod decide;
mod duel_effects;
mod events;
mod legal;

// Les sous-modules partagent leurs fonctions `pub(super)` par ces imports (`use super::*`).
use apply::*;
use duel_effects::*;
use events::*;
use legal::*;

pub use apply::apply;
pub use decide::decide;
pub(crate) use decide::decide_unchecked;
pub use legal::{
    ALTAR_FAME, CITY_ADVANCED_ACTION_COST, CITY_ARTIFACT_COST, CITY_ELITE_UNIT_COST,
    MONASTERY_ADVANCED_ACTION_COST, MONASTERY_HEALING_COST, SPELL_COST, VILLAGE_HEALING_COST,
    bonds_cost, end_turn_allowed, glade_wound_available, leadership_effect, legal_actions,
    recruit_place, recruit_places, wings_of_night_cost,
};
pub(crate) use legal::{
    after_forced_withdrawal, combinations, cooperative_assault_offers, cooperative_by_spell,
    cooperative_candidates, forced_withdrawal_path, holds_a_deed, must_announce_end_of_round,
    out_of_cards, recruitable_units, skill_choice_cards, turn_action_taken,
    wings_of_night_castable,
};

/// Quel joueur doit choisir, et quel type de choix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PendingDecision {
    pub player: PlayerId,
    pub kind: DecisionKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecisionKind {
    /// Choisir une action parmi les actions légales.
    ChooseAction,
}

/// Événements de démarrage : la mise en place lit le scénario (spec 012) ; le hasard est
/// résolu ici, une fois pour toutes, chaque tirage dans le générateur de son usage (spec 038).
/// Le deck est celui du héros, puis on pioche jusqu'à la limite de main (spec 013).
///
/// Spec #191 : un héros par joueur, chacun avec son deck, sa main et sa pile de compétences, le
/// scénario à la taille du nombre de joueurs.
pub fn new_game(config: &GameConfig, rngs: &mut GameRngs) -> Vec<Event> {
    let players: Vec<(PlayerId, Hero)> = config
        .heroes
        .iter()
        .enumerate()
        .filter_map(|(i, &hero)| Some((PlayerId(u8::try_from(i).ok()?), hero)))
        .collect();
    let scenario = config.scenario.for_players(players.len());
    let shape = scenario.shape();
    let tile_order = scenario.form_tile_deck(rngs.rng(RngUsage::Tiles));

    let mut events = vec![
        Event::GameStarted {
            config: config.clone(),
        },
        // MKUE p. 3 : la face de la tuile de départ est donnée par la forme du plateau de jeu.
        Event::TilePlaced {
            tile: shape.starting_tile(),
            position: TilePosition::ORIGIN,
        },
        Event::TileDeckFormed {
            order: tile_order.clone(),
        },
    ];
    // Les premières tuiles viennent du dessus de la pioche (MKUE p. 14).
    let revealed: Vec<(TileId, TilePosition, u8)> = tile_order
        .into_iter()
        .zip(shape.first_positions())
        .map(|(tile, position)| (tile, position, tile_rotation(scenario, rngs)))
        .collect();
    events.extend(
        revealed
            .iter()
            .flat_map(|&(tile, position, rotation)| revealed_tile(tile, position, rotation)),
    );
    for &(player, hero) in &players {
        let mut deck_order = hero.starting_deck();
        deck_order.shuffle(rngs.rng(RngUsage::Deck(player)));
        events.extend([
            // La figurine entre par le portail, au centre de la tuile de départ (MKUE p. 3, p. 7).
            Event::HeroFigurePlaced {
                player,
                hex: Hex::ORIGIN,
            },
            Event::DeckShuffled {
                player,
                order: deck_order.clone(),
            },
        ]);
        // MKUE p. 3 : 5 cartes en main, la limite de main au niveau 1.
        events.extend(
            deck_order
                .into_iter()
                .take(STARTING_HAND_LIMIT)
                .map(|card| Event::CardDrawn { player, card }),
        );
    }
    // Spec 020 : les joueurs réels plus 2 (MKUE p. 3) ; spec #193 : un de plus en Conquête
    // éclair.
    events.push(Event::SourceRolled {
        dice: roll_source(
            source_size(players.len()) + scenario.blitz().extra(),
            rngs.rng(RngUsage::Source),
        ),
    });
    // Spec 030 : les piles d'ennemis (MKUE p. 3), puis les ennemis errants des tuiles déjà posées,
    // dans l'ordre de pose.
    let mut piles = BTreeMap::new();
    for color in EnemyColor::ALL {
        let mut order = GameContent::embedded().enemy_tokens(color);
        order.shuffle(rngs.rng(RngUsage::EnemyPile(color)));
        events.push(Event::EnemyPileShuffled {
            color,
            order: order.clone(),
        });
        piles.insert(color, order);
    }
    // Spec 045 : la pile des jetons de ruines (MKUE p. 3), avec son propre générateur.
    let mut ruin_pile = GameContent::embedded().ruin_tokens();
    ruin_pile.shuffle(rngs.rng(RngUsage::RuinPile));
    events.push(Event::RuinPileShuffled {
        order: ruin_pile.clone(),
    });
    // Aucune défausse à la mise en place : ces jetons ne remélangent rien.
    let mut discards = BTreeMap::new();
    let mut monasteries = 0;
    for (tile, position, rotation) in
        std::iter::once((shape.starting_tile(), TilePosition::ORIGIN, 0)).chain(revealed)
    {
        events.extend(rampaging_tokens(
            tile,
            position,
            rotation,
            None,
            &mut piles,
            &mut discards,
            rngs,
        ));
        events.extend(defenders(
            tile,
            position,
            rotation,
            None,
            &mut piles,
            &mut discards,
            rngs,
        ));
        events.extend(placed_ruins(
            tile,
            position,
            rotation,
            &mut ruin_pile,
            TimeOfDay::Day,
        ));
        monasteries += tile_monasteries(tile, position, rotation).len();
    }
    events.extend(setup_offers(scenario, players.len(), monasteries, rngs));
    // Spec 051 : la pile de compétences du héros (MKUE p. 3), avec son propre générateur ; en solo,
    // la coopérative gardée et la compétitive retirée (Compendium, *Skill Tokens* S5) ; à
    // plusieurs, sans les interactives (MKUE p. 16 ; spec #191, D2).
    // Spec #267 : en coopératif, la coopérative reste (MKUE p. 3 ; Compendium, *Skill Tokens* S5).
    // Spec #206 : en compétition, la compétitive reste avec l'option (MKUE p. 3).
    let cooperative = scenario.scoring() == crate::FinalScoring::Cooperative;
    let solo = players.len() == 1 || cooperative;
    for &(player, hero) in &players {
        let mut skill_pile: Vec<Skill> = Skill::ALL
            .into_iter()
            .filter(|skill| {
                let definition = skill.definition();
                skill.hero() == hero
                    && (solo || !definition.cooperative)
                    && (!definition.competitive || (!solo && scenario.interactions()))
            })
            .collect();
        skill_pile.shuffle(rngs.rng(RngUsage::SkillPile(player)));
        events.push(Event::SkillPileShuffled {
            player,
            order: skill_pile,
        });
    }
    events.extend(dummy_setup(config, rngs));
    // Spec #198 (MKUE p. 20, *Special Rules*) : le fantôme tire sa tactique avant les joueurs.
    let state = events.iter().fold(GameState::default(), apply);
    if dummy_draws_first(&state) {
        events.extend(dummy_tactic(&state, rngs));
    }
    events
}

/// Spec 061 (MKUE p. 15, *At the start of the game*) : le joueur fantôme, avec son propre
/// générateur, dans l'ordre héros (au hasard seulement), compétences, deck ; rien sans fantôme.
fn dummy_setup(config: &GameConfig, rngs: &mut GameRngs) -> Option<Event> {
    if config.scenario.for_players(config.heroes.len()).dummy() == DummyRule::None {
        return None;
    }
    let rng = rngs.rng(RngUsage::Dummy);
    let others: Vec<Hero> = Hero::ALL
        .into_iter()
        .filter(|hero| !config.heroes.contains(hero))
        .collect();
    let hero = match config.dummy_hero {
        // `GameConfig::validate` refuse le héros du joueur (L10).
        DummyHeroChoice::Hero(hero) if !config.heroes.contains(&hero) => hero,
        _ => *others.choose(rng)?,
    };
    // Compendium, *Dummy Player* S1 : ses compétences, comme celles du joueur en solo ; à
    // plusieurs, aucune (spec #198, C6).
    let mut skills: Vec<Skill> = Skill::ALL
        .into_iter()
        .filter(|skill| {
            skill.hero() == hero && config.heroes.len() == 1 && !skill.definition().competitive
        })
        .collect();
    skills.shuffle(rng);
    let mut deck = hero.dummy_deck();
    deck.shuffle(rng);
    Some(Event::DummySetUp {
        hero,
        crystals: GameContent::embedded().dummy_crystals(hero),
        skills,
        deck,
    })
}

/// Spec #442 : l'orientation tirée pour une tuile révélée, droite sans l'option.
fn tile_rotation(scenario: Scenario, rngs: &mut GameRngs) -> u8 {
    if scenario.random_rotation() {
        rngs.rng(RngUsage::TileRotation).random_range(0..6)
    } else {
        0
    }
}

/// Spec #442 : la tuile révélée, puis tournée.
fn revealed_tile(tile: TileId, position: TilePosition, rotation: u8) -> Vec<Event> {
    let mut events = vec![Event::TileRevealed { tile, position }];
    if rotation != 0 {
        events.push(Event::TileRotated { position, rotation });
    }
    events
}

/// Les cases des sites de cette tuile posée à cet emplacement, et leur site, case centrale
/// d'abord puis les côtés dans l'ordre de `Direction::ALL`.
fn tile_sites(tile_id: TileId, position: TilePosition, rotation: u8) -> Vec<(Hex, Site)> {
    let Some(definition) = tile(tile_id) else {
        return Vec::new();
    };
    let spaces = definition.spaces(rotation);
    position
        .hexes()
        .into_iter()
        .zip(spaces)
        .filter_map(|(hex, space)| match space.feature {
            Some(Feature::Site(site)) => Some((hex, site)),
            _ => None,
        })
        .collect()
}

/// Les cases des monastères de cette tuile posée à cet emplacement (spec 041).
fn tile_monasteries(tile_id: TileId, position: TilePosition, rotation: u8) -> Vec<Hex> {
    tile_sites(tile_id, position, rotation)
        .into_iter()
        .filter(|&(_, site)| site == Site::Monastery)
        .map(|(hex, _)| hex)
        .collect()
}

/// La pile du défenseur d'un site : gris pour une forteresse, violet pour une tour de mage
/// (cartes de site Keep et Mage Tower ; spec 043). Les cités attendent la spec 062.
fn defender_color(site: Site) -> Option<EnemyColor> {
    match site {
        Site::Keep => Some(EnemyColor::Grey),
        Site::MageTower => Some(EnemyColor::Violet),
        _ => None,
    }
}

/// Un défenseur face cachée par forteresse et tour de mage de la tuile, tiré comme les autres
/// jetons, pile de secours comprise (cartes de site, *When Revealed* ; specs 031, 033 et 043).
/// Plus aucun jeton nulle part : le site reste sans défenseur (L4).
///
/// Spec 062 : puis, avec `city` (`None` pour des cités fermées), la cité de la tuile entre en jeu
/// avec un défenseur par cercle de sa figurine (MKUE p. 7, 5.g ; carte City, *When Revealed*) ; plus
/// aucun jeton, moins de défenseurs (L1). Spec #502 : avec une moitié droite, chaque moitié a les
/// siens, la gauche d'abord.
fn defenders(
    tile_id: TileId,
    position: TilePosition,
    rotation: u8,
    city: Option<NextCity>,
    piles: &mut BTreeMap<EnemyColor, Vec<EnemyToken>>,
    discards: &mut BTreeMap<EnemyColor, Vec<EnemyToken>>,
    rngs: &mut GameRngs,
) -> Vec<Event> {
    let mut events = Vec::new();
    let sites = tile_sites(tile_id, position, rotation);
    let mut place = |events: &mut Vec<Event>, color: EnemyColor, hex: Hex| {
        let (drawn, token) = draw_enemy_token(color, piles, discards, rngs);
        events.extend(drawn);
        if let Some(token) = token {
            events.push(Event::DefenderPlaced { token, hex });
        }
    };
    for &(hex, site) in &sites {
        if let Some(color) = defender_color(site) {
            place(&mut events, color, hex);
        }
    }
    let Some(NextCity { left, right }) = city else {
        return events;
    };
    events.push(Event::CityPlaced {
        hex: left.hex,
        color: left.color,
        level: left.level,
    });
    events.extend(right.map(|right| Event::MegapolisPlaced {
        city: left.hex,
        hex: right.hex,
        color: right.color,
        level: right.level,
    }));
    for half in std::iter::once(left).chain(right) {
        for &defender in GameContent::embedded().city_garrison(half.color, half.level) {
            place(&mut events, defender, half.hex);
        }
    }
    events
}

/// Un jeton de ruines du dessus de `pile` par ruine de la tuile, face visible de jour, face cachée
/// de nuit (carte *Ancient Ruins*, *When Revealed* ; spec 045). `pile` perd les jetons posés ; vide,
/// rien (impossible : plus de jetons que de ruines, C1).
fn placed_ruins(
    tile_id: TileId,
    position: TilePosition,
    rotation: u8,
    pile: &mut Vec<RuinToken>,
    time: TimeOfDay,
) -> Vec<Event> {
    let mut events = Vec::new();
    for (hex, site) in tile_sites(tile_id, position, rotation) {
        if site != Site::Ruins || pile.is_empty() {
            continue;
        }
        events.push(Event::RuinTokenPlaced {
            token: pile.remove(0),
            hex,
            face_up: time == TimeOfDay::Day,
        });
    }
    events
}

/// Les cases des monastères du plateau de jeu, dans l'ordre des emplacements (spec 041).
pub(crate) fn board_monasteries(map: &crate::Map) -> Vec<Hex> {
    map.tiles()
        .flat_map(|(position, tile)| tile_monasteries(tile, position, map.rotation(position)))
        .collect()
}

/// Une action avancée du dessus de `deck` par monastère, dans l'offre d'unités, à la suite des
/// unités (MKUE p. 7, 5.f ; p. 4, 2.c ; carte du monastère, *Training*). Pioche vide : rien.
fn monastery_cards(deck: &[CommonCard], monasteries: usize) -> Vec<Event> {
    deck.iter()
        .take(monasteries)
        .map(|&card| Event::OfferCardDealt {
            offer: Offer::Units,
            card,
        })
        .collect()
}

/// Les pioches communes et les offres de la mise en place (MKUE p. 3 ; spec 050), chaque pioche
/// avec son générateur : actions avancées, sorts, artefacts, unités régulières, puis d'élite si
/// le scénario les utilise ; puis 3 actions avancées, 3 sorts, 3 unités régulières, et une
/// action avancée par monastère de la mise en place (Compendium, *Map Revealing* S1 ; spec 041).
fn setup_offers(
    scenario: Scenario,
    players: usize,
    monasteries: usize,
    rngs: &mut GameRngs,
) -> Vec<Event> {
    let mut events = Vec::new();
    let mut decks = BTreeMap::new();
    for deck in CommonDeck::ALL {
        if deck == CommonDeck::EliteUnits && !scenario.elite_units() {
            continue;
        }
        let mut order = common_deck_cards(deck, scenario.advanced_actions(), scenario.spells());
        let rng = rngs.rng(RngUsage::CommonDeck(deck));
        order.shuffle(rng);
        // MKUE p. 18 (Première reconnaissance) : sans unité de village dans les trois premières,
        // on remélange ; seul l'ordre final compte (spec 050, Q3).
        if deck == CommonDeck::RegularUnits
            && scenario.village_unit_at_setup()
            && order.iter().any(|card| is_village_unit(*card))
        {
            while !order
                .iter()
                .take(OFFER_SIZE)
                .any(|card| is_village_unit(*card))
            {
                order.shuffle(rng);
            }
        }
        events.push(Event::CommonDeckShuffled {
            deck,
            order: order.clone(),
        });
        decks.insert(deck, order);
    }
    for (offer, deck) in [
        (Offer::AdvancedActions, CommonDeck::AdvancedActions),
        (Offer::Spells, CommonDeck::Spells),
        (Offer::Units, CommonDeck::RegularUnits),
    ] {
        let pile = decks.entry(deck).or_default();
        let size = if offer == Offer::Units {
            unit_offer_size(players) + scenario.blitz().extra()
        } else {
            OFFER_SIZE
        };
        let dealt = size.min(pile.len());
        events.extend(
            pile.drain(..dealt)
                .map(|card| Event::OfferCardDealt { offer, card }),
        );
    }
    let advanced = decks.entry(CommonDeck::AdvancedActions).or_default();
    events.extend(monastery_cards(advanced, monasteries));
    events
}

/// Trois cartes par offre en solo : unités, *actual players plus 2* (MKUE p. 3 ; Compendium,
/// *Setup* S1).
const OFFER_SIZE: usize = 3;

/// Les unités de l'offre : les joueurs réels plus 2 (MKUE p. 3 ; p. 4, 2.c ; spec #191).
fn unit_offer_size(players: usize) -> usize {
    players + 2
}

fn is_village_unit(card: CommonCard) -> bool {
    card.unit().is_some_and(|unit| {
        unit.unit
            .definition()
            .recruit
            .contains(&RecruitSite::Village)
    })
}

/// Un jeton face visible par ennemi errant imprimé sur la tuile, pris sur le dessus de la pile de
/// sa couleur, case centrale d'abord puis les côtés dans l'ordre de `Direction::ALL` (MKUE p. 7,
/// 5.f ; cartes de site *Marauding Orcs* et *Draconum*). `piles` perd les jetons posés.
///
/// Une pile vide est refaite de sa défausse, mélangée avec le générateur de la pile (MKUE p. 3,
/// *Enemy and Ruin token piles* ; spec 031) : `EnemyPileReshuffled` précède alors le jeton posé.
/// `discards` perd la défausse reprise. Rien sur `covered`, que la moitié droite d'une Mégapole
/// recouvre (MKUE p. 18 ; spec #502).
fn rampaging_tokens(
    tile_id: TileId,
    position: TilePosition,
    rotation: u8,
    covered: Option<Hex>,
    piles: &mut BTreeMap<EnemyColor, Vec<EnemyToken>>,
    discards: &mut BTreeMap<EnemyColor, Vec<EnemyToken>>,
    rngs: &mut GameRngs,
) -> Vec<Event> {
    let Some(definition) = tile(tile_id) else {
        return Vec::new();
    };
    let spaces = definition.spaces(rotation);
    let mut events = Vec::new();
    for (hex, space) in position.hexes().into_iter().zip(spaces) {
        let Some(Feature::Rampaging(rampaging)) = space.feature else {
            continue;
        };
        if covered == Some(hex) {
            continue;
        }
        let (drawn, token) = draw_enemy_token(rampaging.color(), piles, discards, rngs);
        events.extend(drawn);
        if let Some(token) = token {
            events.push(Event::EnemyTokenPlaced { token, hex });
        }
    }
    events
}

/// Tire le jeton du dessus de la pile `color` ; `piles` le perd. Pile vide : sa défausse est
/// mélangée pour la refaire, avec le générateur de la pile (MKUE p. 3, *Enemy and Ruin token
/// piles* ; spec 031). Pile et défausse vides : une autre pile qui a encore des jetons, choisie au
/// hasard avec le générateur de la pile vide (spec 033, Q2 ; Compendium, *Scenarios* S5). Rend
/// les `EnemyPileReshuffled` à produire avant le jeton, et le jeton (`None` si plus aucun jeton
/// nulle part).
pub(crate) fn draw_enemy_token(
    color: EnemyColor,
    piles: &mut BTreeMap<EnemyColor, Vec<EnemyToken>>,
    discards: &mut BTreeMap<EnemyColor, Vec<EnemyToken>>,
    rngs: &mut GameRngs,
) -> (Vec<Event>, Option<EnemyToken>) {
    let has_tokens = |piles: &BTreeMap<EnemyColor, Vec<EnemyToken>>,
                      discards: &BTreeMap<EnemyColor, Vec<EnemyToken>>,
                      color: EnemyColor| {
        piles.get(&color).is_some_and(|pile| !pile.is_empty())
            || discards
                .get(&color)
                .is_some_and(|discard| !discard.is_empty())
    };
    let color = if has_tokens(piles, discards, color) {
        color
    } else {
        let others: Vec<EnemyColor> = EnemyColor::ALL
            .into_iter()
            .filter(|&other| other != color && has_tokens(piles, discards, other))
            .collect();
        // Sans autre pile, pas de tirage : le générateur n'avance pas (spec 038).
        if others.is_empty() {
            return (Vec::new(), None);
        }
        match others.choose(rngs.rng(RngUsage::EnemyPile(color))) {
            Some(&other) => other,
            None => return (Vec::new(), None),
        }
    };
    let mut events = Vec::new();
    let pile = piles.entry(color).or_default();
    if pile.is_empty() {
        let mut order = discards.remove(&color).unwrap_or_default();
        order.shuffle(rngs.rng(RngUsage::EnemyPile(color)));
        events.push(Event::EnemyPileReshuffled {
            color,
            order: order.clone(),
        });
        *pile = order;
    }
    let token = (!pile.is_empty()).then(|| pile.remove(0));
    (events, token)
}

/// Vrai si cette case porte une forteresse ou une tour de mage : son jeton est un défenseur, pas
/// un ennemi errant (MKUE p. 7, 4.b et 4.c ; spec 043).
///
/// Spec 062 : les cités aussi ; leurs jetons sont leurs défenseurs.
pub(crate) fn is_fortified_site(state: &GameState, hex: Hex) -> bool {
    matches!(
        state.map.space(hex).and_then(|space| space.feature),
        Some(Feature::Site(Site::Keep | Site::MageTower | Site::City(_)))
    )
}

/// Spec #191 (MKUE p. 7, 8.a à 8.e) : la figurine d'un autre joueur que `player` est sur cette
/// case, hors du portail, qui en accueille plusieurs (8.d).
pub(crate) fn other_player_on(state: &GameState, player: PlayerId, hex: Hex) -> bool {
    let portal = matches!(
        state.map.space(hex).and_then(|space| space.feature),
        Some(Feature::Site(Site::Portal))
    );
    // Spec #193 (MKUE p. 7, 8.d) : une cité conquise accueille plusieurs figurines.
    let conquered_city = state.city(hex).is_some_and(|city| city.is_conquered());
    // Spec #197 (MKUE p. 13, 6.d) : les participants de l'assaut coopératif s'y retrouvent.
    let cooperative_city = state.cooperative_assault.as_ref().is_some_and(|assault| {
        state.site_hexes(assault.city).contains(&hex) && assault.involves(player)
    });
    !portal
        && !conquered_city
        && !cooperative_city
        && state
            .players
            .iter()
            .enumerate()
            .any(|(i, p)| i != usize::from(player.0) && p.figure == Some(hex))
}

/// Spec #194 (MKUE p. 12, 1.a à 1.d) : le joueur que `player` peut attaquer sur sa case, si le
/// combat entre joueurs est permis : scénario qui le permet, ni combat ni autre combat entre
/// joueurs ce tour, fin de manche non annoncée, derniers tours non lancés, jeton d'ordre du tour
/// de l'autre face visible.
pub(crate) fn attackable_player(state: &GameState, player: PlayerId) -> Option<PlayerId> {
    let p = state.player(player)?;
    let hex = p.figure?;
    let allowed = state
        .scenario
        .is_some_and(|scenario| scenario.player_combat())
        && state.duel.is_none()
        && p.combat.is_none()
        // Issue #504 (MKUE p. 6, 3.b) : sans carte au début du tour, il faut annoncer.
        && !must_announce_end_of_round(p)
        && !state.round_end_announced()
        && state.last_turn == LastTurn::NotAnnounced
        && other_player_on(state, player, hex);
    if !allowed {
        return None;
    }
    state
        .players
        .iter()
        .enumerate()
        .find(|(i, other)| {
            *i != usize::from(player.0) && other.figure == Some(hex) && !other.round_order_flipped
        })
        .and_then(|(i, _)| u8::try_from(i).ok().map(PlayerId))
}

/// Spec #194 (MKUE p. 8, 1.a) : la forteresse d'un autre joueur, présent, qu'on peut attaquer en y
/// entrant : un assaut contre lui, sans défenseur tiré.
pub(crate) fn attackable_owner_in_keep(state: &GameState, player: PlayerId, hex: Hex) -> bool {
    owner_in_keep(state, player, hex)
        && state
            .scenario
            .is_some_and(|scenario| scenario.player_combat())
        && state.duel.is_none()
        && !state.round_end_announced()
        // Issue #504 : comme `attackable_player`.
        && !state.player(player).is_some_and(must_announce_end_of_round)
        && state.last_turn == LastTurn::NotAnnounced
        && state
            .others_keep(player, hex)
            .is_some_and(|owner| !state.round_order_flipped(owner))
}

/// Vrai si cette case porte une cité (spec 062).
pub(crate) fn is_city(state: &GameState, hex: Hex) -> bool {
    matches!(
        state.map.space(hex).and_then(|space| space.feature),
        Some(Feature::Site(Site::City(_)))
    )
}

/// Les niveaux que le scénario donne à la prochaine cité révélée, selon le nombre de cités déjà en
/// jeu ; `None` si les cités sont fermées (MKUE p. 18, *City Levels* ; spec 062). Spec #502 (MKUE
/// p. 18, *Megapolis*) : la Mégapole partage le sien, arrondi au-dessus à gauche, puis à droite.
fn next_city_levels(state: &GameState) -> Option<(u8, Option<u8>)> {
    let scenario = state.scenario?;
    let CityRule::Levels(levels) = scenario.cities() else {
        return None;
    };
    let index = state.cities.len();
    Some(
        match scenario
            .megapolis()
            .filter(|_| scenario.is_megapolis(index))
        {
            Some(level) => (level.div_ceil(2), Some(level / 2)),
            None => (levels.level(index), None),
        },
    )
}

/// La prochaine cité révélée.
#[derive(Clone, Copy)]
struct NextCity {
    left: crate::CityHalf,
    /// La moitié droite, d'une Mégapole (spec #502).
    right: Option<crate::CityHalf>,
}

/// La cité que cette tuile révèle, `None` sans cité ou si les cités sont fermées. Sa carte est celle
/// de la couleur imprimée ; avec les cités au hasard, elle est tirée parmi celles qui ne sont pas en
/// jeu (MKUE p. 16, *Random Cities* ; spec #438). Spec #502 : la moitié droite d'une Mégapole est
/// toujours tirée ainsi, pour la case à l'est (MKUE p. 18, *Megapolis*).
fn next_city(
    state: &GameState,
    tile_id: TileId,
    position: TilePosition,
    rotation: u8,
    rngs: &mut GameRngs,
) -> Option<NextCity> {
    let (hex, printed) = tile_sites(tile_id, position, rotation)
        .into_iter()
        .find_map(|(hex, site)| match site {
            Site::City(color) => Some((hex, color)),
            _ => None,
        })?;
    let (level, right_level) = next_city_levels(state)?;
    let random = state
        .scenario
        .is_some_and(|scenario| scenario.random_cities());
    let mut free: Vec<BasicColor> = BasicColor::ALL
        .into_iter()
        .filter(|&color| {
            let mut in_play = state.cities.values();
            in_play.all(|city| city.color != color)
        })
        .collect();
    let mut draw = |free: &[BasicColor]| free.choose(rngs.rng(RngUsage::CityCard)).copied();
    let color = if random { draw(&free) } else { None }.unwrap_or(printed);
    free.retain(|&one| one != color);
    let right = right_level.and_then(|level| {
        Some(crate::CityHalf {
            hex: position.hex_at(Direction::E),
            color: draw(&free)?,
            level,
        })
    });
    Some(NextCity {
        left: crate::CityHalf { hex, color, level },
        right,
    })
}

/// Vrai si un pas vers cette case est un assaut : forteresse ou tour de mage non conquise
/// (MKUE p. 7, 4.a ; spec 043).
///
/// Spec 062 : une cité en jeu non conquise ; une cité fermée n'est jamais en jeu.
pub(crate) fn is_assault_target(state: &GameState, hex: Hex) -> bool {
    if is_city(state, hex) {
        return state.city(hex).is_some_and(|city| !city.is_conquered());
    }
    is_fortified_site(state, hex) && !state.shields.contains_key(&hex)
}

/// Les cases des ennemis errants : les jetons du plateau de jeu sans les défenseurs (spec 043) ni
/// les jetons d'un site d'aventure (spec 044 ; MKUE p. 7, 4.d). Seuls eux bloquent une case, sont
/// provoqués, défiés ou évités par les trajets.
pub(crate) fn rampaging_enemies(state: &GameState) -> Vec<Hex> {
    state
        .enemy_tokens
        .keys()
        .copied()
        .filter(|&hex| !is_fortified_site(state, hex) && !is_adventure_site(state, hex))
        .collect()
}

/// Vrai si cette case porte un site d'aventure (spec 044).
pub(crate) fn is_adventure_site(state: &GameState, hex: Hex) -> bool {
    matches!(
        state.map.space(hex).and_then(|space| space.feature),
        Some(Feature::Site(site)) if site.is_adventure()
    )
}

/// Les forteresses et tours de mage du plateau de jeu, qu'un pas ou un trajet peut assaillir
/// (spec 043).
///
/// Spec #191 : et les forteresses des autres joueurs, qu'un trajet ne traverse pas non plus.
///
/// Spec #502 : et la moitié droite d'une Mégapole, que la tuile n'imprime pas.
fn assault_targets(state: &GameState, player: PlayerId) -> Vec<Hex> {
    let printed = state
        .map
        .tiles()
        .flat_map(|(position, tile)| tile_sites(tile, position, state.map.rotation(position)))
        .map(|(hex, _)| hex);
    let right_halves = state
        .cities
        .values()
        .filter_map(|city| city.second)
        .map(|half| half.hex);
    printed
        .chain(right_halves)
        .filter(|&hex| is_assault_for(state, player, hex))
        .collect()
}

/// Spec #191 : un pas vers cette case est un assaut, forteresse d'un autre joueur comprise.
pub(crate) fn is_assault_for(state: &GameState, player: PlayerId, hex: Hex) -> bool {
    is_assault_target(state, hex) || state.others_keep(player, hex).is_some()
}

/// Spec #191 (D3 ; MKUE p. 7, 8.a et 8.b) : la forteresse d'un autre joueur où il se trouve :
/// y entrer serait l'attaquer, interdit ici.
///
/// Spec #198 : la forteresse d'un allié présent aussi.
pub(crate) fn owner_in_keep(state: &GameState, player: PlayerId, hex: Hex) -> bool {
    state
        .keep_owner(player, hex)
        .is_some_and(|owner| state.figure(owner) == Some(hex))
}

/// L'assaut qui commence par le pas de `from` vers le site `site` (MKUE p. 7, 4.a ; spec 043) :
/// Réputation −1 quelle que soit l'issue (Compendium, *Combat* Q16). Sans défenseur (plus aucun
/// jeton à la révélation, L4), le site est conquis aussitôt.
///
/// Spec #191 (carte *Keep*, *Other Player's Keeps*) : la forteresse d'un autre joueur, absent, est
/// défendue par un jeton gris tiré au hasard, fortifié comme tout défenseur.
fn assault_events(
    state: &GameState,
    player: PlayerId,
    from: Hex,
    site: Hex,
    rngs: &mut GameRngs,
) -> Vec<Event> {
    let mut events = Vec::new();
    let mut garrison = false;
    // Spec #194 : le propriétaire présent est attaqué, pas défendu par un jeton.
    let owner_present = owner_in_keep(state, player, site);
    if state.others_keep(player, site).is_some() && !owner_present {
        let mut piles = state.enemy_piles.clone();
        let mut discards = state.enemy_discards.clone();
        let (drawn, token) = draw_enemy_token(EnemyColor::Grey, &mut piles, &mut discards, rngs);
        events.extend(drawn);
        if let Some(token) = token {
            garrison = true;
            events.push(Event::DefenderPlaced { token, hex: site });
            events.push(Event::EnemyTokenRevealed { hex: site, token });
        }
    }
    events.extend([
        Event::AssaultStarted { player, site, from },
        Event::ReputationChanged { player, change: -1 },
    ]);
    if !garrison && !owner_present && !state.is_defended(site) {
        // Spec 062 (L1) : une cité sans défenseur est conquise sans Bouclier.
        events.push(if let Some((home, _)) = state.city_of(site) {
            Event::CityConquered {
                hex: home,
                leader: player,
            }
        } else {
            Event::SiteConquered { player, hex: site }
        });
        // Spec 064 : la dernière cité conquise annonce le dernier tour.
        events.extend(crate::game_end::conquest_last_turn(state, player, &events));
    }
    events
}

/// De jour (`time`), les défenseurs face cachée voisins de `hex` sont retournés (cartes de site ;
/// Compendium, *Movement* S8 ; spec 043, Q4) ; de nuit, rien (*Miscellaneous* S10), sauf ceux
/// d'une cité (carte City : *even at Night* ; spec 062). `pending` : les événements produits mais
/// pas encore appliqués (défenseurs posés ou déjà retournés).
fn reveals_next_to(state: &GameState, time: TimeOfDay, hex: Hex, pending: &[Event]) -> Vec<Event> {
    let mut hidden: BTreeMap<Hex, Vec<EnemyToken>> = state
        .face_down
        .iter()
        .map(|hex| (*hex, state.enemy_tokens_at(*hex).to_vec()))
        .collect();
    // Spec #502 : les cases d'une même cité, ensemble ; à côté de l'une, tous sont retournés.
    let mut cities: Vec<Vec<Hex>> = state
        .cities
        .iter()
        .map(|(home, city)| city.hexes(*home).collect())
        .collect();
    for event in pending {
        match event {
            Event::DefenderPlaced { token, hex } => {
                hidden.entry(*hex).or_default().push(*token);
            }
            Event::EnemyTokenRevealed { hex, .. } => {
                hidden.remove(hex);
            }
            Event::CityPlaced { hex, .. } => cities.push(vec![*hex]),
            Event::MegapolisPlaced { city, hex, .. } => {
                if let Some(hexes) = cities.iter_mut().find(|hexes| hexes.contains(city)) {
                    hexes.push(*hex);
                }
            }
            _ => {}
        }
    }
    hidden
        .into_iter()
        .filter(
            |(defender, _)| match cities.iter().find(|hexes| hexes.contains(defender)) {
                Some(hexes) => hexes.iter().any(|one| one.is_adjacent(hex)),
                None => defender.is_adjacent(hex) && time == TimeOfDay::Day,
            },
        )
        .flat_map(|(hex, tokens)| {
            tokens
                .into_iter()
                .map(move |token| Event::EnemyTokenRevealed { hex, token })
        })
        .collect()
}

/// Le moment des révélations du joueur : le Jour avec l'Amulette du soleil (spec 055, Q6), sinon
/// celui du plateau.
fn reveal_time(state: &GameState, player: PlayerId) -> TimeOfDay {
    state
        .player(player)
        .map_or(state.time_of_day, |p| p.gold_time(state.time_of_day))
}

/// La figurine entre sur `hex` : son jeton de ruines face cachée est retourné (carte *Ancient
/// Ruins* ; Compendium, *Movement* S8 ; spec 045), sans rien tirer ni obliger à rien (FAQ p3).
fn ruin_reveal(state: &GameState, hex: Hex) -> Option<Event> {
    let placed = state.ruins.get(&hex)?;
    (!placed.face_up).then_some(Event::RuinTokenRevealed {
        hex,
        token: placed.token,
    })
}

/// Le joueur doit choisir tant qu'il a une action légale : une carte en main (toute carte se
/// joue au moins de côté), un déplacement (spec 014) ou une exploration (spec 015) qu'il peut
/// payer, ou finir son tour (spec 016).
pub fn pending_decision(state: &GameState) -> Option<PendingDecision> {
    let player = decider(state)?;
    (!available_actions(state, player).is_empty()).then_some(PendingDecision {
        player,
        kind: DecisionKind::ChooseAction,
    })
}

/// Le joueur qui choisirait, s'il a une action.
fn decider(state: &GameState) -> Option<PlayerId> {
    // Spec 023 : entre deux manches, et après la dernière, personne ne choisit ; spec 063 : ni
    // après la fin de partie.
    // Spec 055 (Q2) : sauf le choix des bannières à reprendre, qui attend entre les deux manches.
    // Spec #198 : ni le retrait de tactique par l'équipe.
    if state.game_end.is_some()
        || (state.round_over
            && state.team_removal.is_empty()
            && !state.players.iter().any(|p| p.banner_reclaim))
    {
        return None;
    }
    if state.is_multiplayer() {
        multiplayer_decider(state)
    } else {
        Some(PlayerId::SOLO)
    }
}

/// Spec #201 : la décision en attente et les actions légales de son joueur, d'un seul calcul des
/// actions (`pending_decision` puis `legal_actions` en font trois).
pub(crate) fn decision_and_legal(state: &GameState) -> Option<(PendingDecision, Vec<Action>)> {
    let player = decider(state)?;
    let available = available_actions(state, player);
    (!available.is_empty()).then(|| {
        (
            PendingDecision {
                player,
                kind: DecisionKind::ChooseAction,
            },
            legal_among(available),
        )
    })
}

/// Joue une action sur une copie de l'état, sans journal, comme la boucle de partie : un combat forcé
/// s'engage dans la même décision (spec #303, C3).
pub fn simulate(
    state: &GameState,
    player: PlayerId,
    action: &Action,
    rngs: &mut GameRngs,
) -> Result<GameState, ActionError> {
    let events = decide(state, player, action, rngs)?;
    let events = crate::runner::with_forced_engagement(state, player, events, rngs);
    Ok(events.iter().fold(state.clone(), apply))
}
