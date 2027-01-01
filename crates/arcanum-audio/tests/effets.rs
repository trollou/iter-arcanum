//! Spec 081 : les effets sonores du directeur (C12 à C15, C17, C29). Événements écrits à la main,
//! aucune partie à jouer. Aucune règle du livret.

use std::time::Duration;

use arcanum_audio::{AudioCommand, AudioDirector, Cue, Landscape, Outcome, SoundSituation};
use arcanum_core::TimeOfDay::{Day, Night};
use arcanum_core::{
    BasicAction, CardId, CardPlay, CommonCard, DeedCard, Effect, Enemy, EnemyToken, GameConfig,
    GameEndReason, Hero, Hex, Offer, PlayerEvent, PlayerId, Scenario, SidewaysEffect, Spell,
    TileId, TilePosition, Unit, UnitCard,
};

const STEP: Duration = Duration::from_millis(150);
const SOLO: PlayerId = PlayerId::SOLO;
const EXPLORATION: SoundSituation = SoundSituation::Exploration(Day, Some(Landscape::Open));

/// Le directeur déjà en exploration de jour : seules les commandes d'effets restent à voir.
fn director() -> AudioDirector {
    let mut director = AudioDirector::new(STEP);
    director.update(EXPLORATION, &[]);
    director
}

/// Les effets rendus : l'effet, son numéro de lecture et son délai.
fn cues(commands: &[AudioCommand]) -> Vec<(Cue, usize, Duration)> {
    commands
        .iter()
        .filter_map(|command| match *command {
            AudioCommand::Cue { cue, nth, delay } => Some((cue, nth, delay)),
            _ => None,
        })
        .collect()
}

/// Les seuls effets (sans numéro ni délai) d'une image.
fn cue_names(situation: SoundSituation, events: &[PlayerEvent]) -> Vec<Cue> {
    let mut director = director();
    cues(&director.update(situation, events))
        .into_iter()
        .map(|(cue, _, _)| cue)
        .collect()
}

fn enemy() -> EnemyToken {
    EnemyToken::new(Enemy::Prowlers, 1)
}

fn wound() -> CardId {
    CardId::new(DeedCard::Wound, 1)
}

fn hex() -> Hex {
    Hex::new(0, 0)
}

fn moved(player: PlayerId) -> PlayerEvent {
    PlayerEvent::HeroMoved {
        player,
        from: hex(),
        to: Hex::new(1, 0),
        cost: 2,
    }
}

fn wounds_taken() -> PlayerEvent {
    PlayerEvent::WoundsTaken {
        player: SOLO,
        enemy: enemy(),
        wounds: vec![wound()],
    }
}

fn played(card: DeedCard, play: CardPlay) -> PlayerEvent {
    PlayerEvent::CardPlayed {
        player: SOLO,
        card: CardId::new(card, 1),
        play,
        effect: Effect::Move(2),
    }
}

fn boosted() -> CardPlay {
    CardPlay::Boosted {
        option: 0,
        discard: None,
        set_dice: [None, None],
        with: None,
        extra_mana: None,
        gain: None,
    }
}

fn basic() -> CardPlay {
    CardPlay::Basic {
        option: 0,
        discard: None,
        mana: None,
        with: None,
        gain: None,
        die: None,
    }
}

fn unit() -> UnitCard {
    UnitCard {
        unit: Unit::Peasants,
        copy: 1,
    }
}

/// Une ligne de la table des effets de la spec par événement, sauf la fin de partie (C29).
fn table() -> Vec<(PlayerEvent, Option<Cue>)> {
    vec![
        (
            PlayerEvent::RoundStarted {
                round: 1,
                time_of_day: Day,
            },
            Some(Cue::Rooster),
        ),
        (
            PlayerEvent::RoundStarted {
                round: 2,
                time_of_day: Night,
            },
            Some(Cue::Owl),
        ),
        // Le premier jour n'a pas de `RoundStarted` : son coq vient du début de la partie.
        (
            PlayerEvent::GameStarted {
                config: GameConfig {
                    seed: 1,
                    scenario: Scenario::first_reconnaissance(),
                    heroes: vec![Hero::Arythea],
                    dummy_hero: Default::default(),
                    player_names: Vec::new(),
                    seats: Vec::new(),
                },
            },
            Some(Cue::Rooster),
        ),
        (moved(SOLO), Some(Cue::Footstep)),
        (
            PlayerEvent::TileRevealed {
                tile: TileId::Countryside(1),
                position: TilePosition::containing(hex()),
            },
            Some(Cue::TileRevealed),
        ),
        (
            PlayerEvent::CombatStarted {
                player: SOLO,
                enemies: vec![(hex(), enemy())],
            },
            Some(Cue::CombatStart),
        ),
        (
            PlayerEvent::EnemyBlocked {
                player: SOLO,
                enemy: enemy(),
            },
            Some(Cue::Block),
        ),
        (PlayerEvent::AttackFailed { player: SOLO }, Some(Cue::Miss)),
        (PlayerEvent::BlockFailed { player: SOLO }, Some(Cue::Miss)),
        (wounds_taken(), Some(Cue::Wound)),
        (
            PlayerEvent::WoundFromCard {
                player: SOLO,
                card: CardId::new(DeedCard::Basic(BasicAction::March), 1),
                wound: wound(),
            },
            Some(Cue::Wound),
        ),
        (
            PlayerEvent::UnitWounded {
                player: SOLO,
                unit: unit(),
                wounds: 1,
            },
            Some(Cue::Wound),
        ),
        (
            PlayerEvent::EnemiesDefeated {
                player: SOLO,
                enemies: vec![enemy()],
                fame: 2,
            },
            Some(Cue::EnemyDefeated),
        ),
        (
            PlayerEvent::EnemyDestroyed {
                player: SOLO,
                enemy: enemy(),
            },
            Some(Cue::EnemyDefeated),
        ),
        (
            PlayerEvent::CombatEnded { player: SOLO },
            Some(Cue::CombatEnd),
        ),
        // Démolition (spells.ron), effet de base ou renforcé : un sort lancé.
        (
            played(DeedCard::Spell(Spell::Demolish), boosted()),
            Some(Cue::Spell),
        ),
        // Joué de côté, un sort n'est pas lancé.
        (
            played(
                DeedCard::Spell(Spell::Demolish),
                CardPlay::Sideways(SidewaysEffect::Move),
            ),
            None,
        ),
        // Détermination n'est pas un sort.
        (
            played(DeedCard::Basic(BasicAction::Determination), basic()),
            None,
        ),
        (
            PlayerEvent::SiteConquered {
                player: SOLO,
                hex: hex(),
            },
            Some(Cue::Conquest),
        ),
        (
            PlayerEvent::CityConquered {
                hex: hex(),
                leader: SOLO,
            },
            Some(Cue::Conquest),
        ),
        (
            PlayerEvent::LevelGained {
                player: SOLO,
                level: 2,
            },
            Some(Cue::LevelUp),
        ),
        (
            PlayerEvent::UnitRecruited {
                player: SOLO,
                unit: unit(),
                cost: 4,
            },
            Some(Cue::Recruit),
        ),
        (
            PlayerEvent::KnockedOut {
                player: SOLO,
                cards: vec![],
            },
            Some(Cue::KnockedOut),
        ),
        (
            PlayerEvent::LastTurnAnnounced { player: SOLO },
            Some(Cue::LastTurn),
        ),
        // Rien d'autre ne sonne (Hors périmètre) : une carte piochée, par exemple.
        (
            PlayerEvent::CardDrawn {
                player: SOLO,
                card: None,
            },
            None,
        ),
    ]
}

#[test]
fn events_map_to_cues() {
    // C12
    for (event, expected) in table() {
        let mut heard = cue_names(EXPLORATION, std::slice::from_ref(&event));
        // Un pas s'entend deux fois par case (spec #523, C13).
        heard.dedup();
        assert_eq!(heard, expected.into_iter().collect::<Vec<_>>(), "{event:?}");
    }
}

#[test]
fn same_cue_once_per_frame() {
    // C13
    let events = [wounds_taken(), wounds_taken(), wounds_taken()];
    assert_eq!(cue_names(EXPLORATION, &events), vec![Cue::Wound]);
}

#[test]
fn footsteps_follow_the_walk() {
    // Spec #523, C13 : deux bruits par case, un à chaque pied posé par la figurine.
    let mut director = AudioDirector::new(Duration::from_millis(550));
    director.update(EXPLORATION, &[]);
    let events = [moved(SOLO), moved(SOLO), moved(SOLO)];
    assert_eq!(
        cues(&director.update(EXPLORATION, &events)),
        vec![
            (Cue::Footstep, 0, Duration::ZERO),
            (Cue::Footstep, 1, Duration::from_millis(275)),
            (Cue::Footstep, 2, Duration::from_millis(550)),
            (Cue::Footstep, 3, Duration::from_millis(825)),
            (Cue::Footstep, 4, Duration::from_millis(1100)),
            (Cue::Footstep, 5, Duration::from_millis(1375)),
        ]
    );
}

#[test]
fn at_most_four_cues_per_frame() {
    // C15 : les quatre premiers dans l'ordre de la table, quel que soit l'ordre des événements.
    let events = [
        PlayerEvent::LevelGained {
            player: SOLO,
            level: 2,
        },
        PlayerEvent::CombatEnded { player: SOLO },
        wounds_taken(),
        PlayerEvent::AttackFailed { player: SOLO },
        PlayerEvent::RoundStarted {
            round: 1,
            time_of_day: Day,
        },
        moved(SOLO),
    ];
    assert_eq!(
        cue_names(EXPLORATION, &events),
        vec![
            Cue::Rooster,
            Cue::Footstep,
            Cue::Footstep,
            Cue::Miss,
            Cue::Wound
        ]
    );
}

#[test]
fn cue_plays_are_numbered() {
    // C16, côté directeur : chaque lecture d'un effet a son numéro, pour la variante.
    let mut director = director();
    let numbers: Vec<usize> = (0..4)
        .flat_map(|_| cues(&director.update(EXPLORATION, &[wounds_taken()])))
        .map(|(_, nth, _)| nth)
        .collect();
    assert_eq!(numbers, vec![0, 1, 2, 3]);
}

#[test]
fn only_the_human_player_is_heard() {
    // C17 : le fantôme (spec 061) ne fait aucun bruit, sauf la fin de partie, pour tout joueur.
    let other = PlayerId(1);
    let events = [
        moved(other),
        PlayerEvent::CombatEnded { player: other },
        PlayerEvent::CityConquered {
            hex: hex(),
            leader: other,
        },
    ];
    assert_eq!(cue_names(EXPLORATION, &events), vec![]);
    let over = SoundSituation::GameOver(Day, Outcome::Victory);
    let ended = PlayerEvent::GameEnded {
        reason: GameEndReason::CityRevealed,
    };
    assert_eq!(cue_names(over, &[ended]), vec![Cue::Victory]);
}

#[test]
fn game_ended_plays_victory_or_defeat() {
    // C29 : le jingle suit l'issue portée par la situation ; défaite hors fin de partie.
    let ended = PlayerEvent::GameEnded {
        reason: GameEndReason::LastRound,
    };
    let cases = [
        (
            SoundSituation::GameOver(Night, Outcome::Victory),
            Cue::Victory,
        ),
        (
            SoundSituation::GameOver(Night, Outcome::Defeat),
            Cue::Defeat,
        ),
        (EXPLORATION, Cue::Defeat),
    ];
    for (situation, expected) in cases {
        assert_eq!(
            cue_names(situation, std::slice::from_ref(&ended)),
            vec![expected],
            "{situation:?}"
        );
    }
}

#[test]
fn combat_ended_with_enemies_left_plays_combat_lost() {
    // Issue #209 : la fin d'un combat suit son issue, lue dans la vue ; échec si un ennemi reste.
    let ended = PlayerEvent::CombatEnded { player: SOLO };
    let cases = [
        (Outcome::Victory, Cue::CombatEnd),
        (Outcome::Defeat, Cue::CombatLost),
    ];
    for (outcome, expected) in cases {
        let mut director = director();
        director.set_combat_outcome(outcome);
        let heard: Vec<Cue> = cues(&director.update(EXPLORATION, std::slice::from_ref(&ended)))
            .into_iter()
            .map(|(cue, _, _)| cue)
            .collect();
        assert_eq!(heard, vec![expected], "{outcome:?}");
    }
}

// --- Spec #17 : sons manquants (C1 à C7) ---

fn spell_card() -> CardId {
    CardId::new(DeedCard::Spell(Spell::Demolish), 1)
}

fn turn_ended(player: PlayerId) -> PlayerEvent {
    PlayerEvent::TurnEnded { player }
}

fn unit_healed() -> PlayerEvent {
    PlayerEvent::UnitHealed {
        player: SOLO,
        unit: unit(),
        cost: 1,
    }
}

#[test]
fn turn_end_sounds() {
    // Spec #17, C1
    assert_eq!(
        cue_names(EXPLORATION, &[turn_ended(SOLO)]),
        vec![Cue::TurnEnd]
    );
}

#[test]
fn round_end_only_owl() {
    // Spec #17, C2 (Q2) : la fin de manche n'a que le hibou, la fin de tour se tait.
    let events = [
        turn_ended(SOLO),
        PlayerEvent::RoundEnded { round: 1 },
        PlayerEvent::RoundStarted {
            round: 2,
            time_of_day: Night,
        },
    ];
    assert_eq!(cue_names(EXPLORATION, &events), vec![Cue::Owl]);
}

#[test]
fn healing_sounds() {
    // Spec #17, C3 (Q5) : héros ou unité, quelle que soit la source ; l'achat seul se tait.
    let healed = PlayerEvent::WoundsHealed {
        player: SOLO,
        wounds: vec![wound()],
    };
    assert_eq!(cue_names(EXPLORATION, &[healed]), vec![Cue::Heal]);
    assert_eq!(cue_names(EXPLORATION, &[unit_healed()]), vec![Cue::Heal]);
    let bought = PlayerEvent::HealingBought {
        player: SOLO,
        cost: 3,
    };
    assert_eq!(cue_names(EXPLORATION, &[bought]), vec![]);
}

#[test]
fn buying_sounds_like_recruiting() {
    // Spec #17, C4 (Q6) : tout achat avec de l'influence sonne comme un recrutement.
    let purchases = [
        PlayerEvent::SpellBought {
            player: SOLO,
            card: spell_card(),
            cost: 7,
        },
        PlayerEvent::AdvancedActionBought {
            player: SOLO,
            card: spell_card(),
            cost: 6,
        },
        PlayerEvent::ArtifactBought {
            player: SOLO,
            cost: 12,
        },
    ];
    for event in purchases {
        assert_eq!(
            cue_names(EXPLORATION, std::slice::from_ref(&event)),
            vec![Cue::Recruit],
            "{event:?}"
        );
    }
    // Une carte gagnée sans achat (récompense) reste muette.
    let gained = PlayerEvent::OfferCardGained {
        player: SOLO,
        offer: Offer::Spells,
        card: CommonCard::Deed(spell_card()),
        to: Default::default(),
    };
    assert_eq!(cue_names(EXPLORATION, &[gained]), vec![]);
}

#[test]
fn burning_and_plundering_sound() {
    // Spec #17, C5 (Q7) : un seul son de flammes, à la victoire sur le gardien du monastère.
    let burned = PlayerEvent::MonasteryBurned {
        player: SOLO,
        hex: hex(),
    };
    let plundered = PlayerEvent::VillagePlundered { player: SOLO };
    let started = PlayerEvent::MonasteryBurnStarted {
        player: SOLO,
        hex: hex(),
    };
    assert_eq!(cue_names(EXPLORATION, &[burned]), vec![Cue::Burn]);
    assert_eq!(cue_names(EXPLORATION, &[plundered]), vec![Cue::Burn]);
    assert_eq!(cue_names(EXPLORATION, &[started]), vec![]);
}

#[test]
fn two_unit_heals_give_one_heal() {
    // Spec #17, C6 : un même effet une fois par image (spec 081, C13).
    let events = [unit_healed(), unit_healed()];
    assert_eq!(cue_names(EXPLORATION, &events), vec![Cue::Heal]);
}

#[test]
fn other_players_turn_end_is_silent() {
    // Spec #17, C7 : le fantôme ne fait pas de bruit (spec 081, C17).
    assert_eq!(cue_names(EXPLORATION, &[turn_ended(PlayerId(1))]), vec![]);
}

// --- Spec #17 : clics (C8 à C11) ---

/// Les effets d'une image après `clicks` clics de bouton.
fn cue_names_after_clicks(clicks: usize, events: &[PlayerEvent]) -> Vec<Cue> {
    let mut director = director();
    for _ in 0..clicks {
        director.clicked();
    }
    cues(&director.update(EXPLORATION, events))
        .into_iter()
        .map(|(cue, _, _)| cue)
        .collect()
}

#[test]
fn click_sounds() {
    // Spec #17, C8 et C9 : un `Click` par image, quel que soit le nombre de clics.
    assert_eq!(cue_names_after_clicks(1, &[]), vec![Cue::Click]);
    assert_eq!(cue_names_after_clicks(2, &[]), vec![Cue::Click]);
}

#[test]
fn click_yields_to_game_effect() {
    // Spec #17, C10 : « Recruter » cliqué ne donne que les pièces.
    let recruited = PlayerEvent::UnitRecruited {
        player: SOLO,
        unit: unit(),
        cost: 4,
    };
    assert_eq!(cue_names_after_clicks(1, &[recruited]), vec![Cue::Recruit]);
}

#[test]
fn click_is_heard_once() {
    // Spec #17, C8 : le clic signalé sonne à l'image qui suit, pas aux suivantes ; sans clic
    // (un raccourci clavier, C11), rien.
    let mut director = director();
    director.clicked();
    director.update(EXPLORATION, &[]);
    assert_eq!(cues(&director.update(EXPLORATION, &[])), vec![]);
    assert_eq!(cue_names_after_clicks(0, &[]), vec![]);
}

#[test]
fn level_up_still_plays_level_up() {
    // Spec #17, C18 : seul le fichier change, sous le même nom.
    let gained = PlayerEvent::LevelGained {
        player: SOLO,
        level: 3,
    };
    assert_eq!(cue_names(EXPLORATION, &[gained]), vec![Cue::LevelUp]);
    assert_eq!(Cue::LevelUp.file_stem(), "level_up");
}

// --- Spec #21 : les cartes retournées par le joueur fantôme ---

/// Le tour du fantôme qui retourne `count` cartes (Rage n° 101, 102…).
fn dummy_turn(count: u16) -> PlayerEvent {
    PlayerEvent::DummyTurnPlayed {
        cards: (101..101 + count)
            .map(|copy| CardId::new(DeedCard::Basic(BasicAction::Rage), copy))
            .collect(),
    }
}

#[test]
fn dummy_turn_slides_one_card_each() {
    // Spec #21, C13 : un glissement par carte, espacés comme le retournement à l'écran.
    let mut director = director();
    let slides: Vec<(Cue, usize, Duration)> = (0..5)
        .map(|nth| (Cue::CardSlide, nth, Duration::from_millis(250) * nth as u32))
        .collect();
    assert_eq!(
        cues(&director.update(EXPLORATION, &[dummy_turn(5)])),
        slides
    );
}

#[test]
fn turn_end_and_card_slides_together() {
    // Spec #21, C15 : la fin du tour et les glissements dans la même image ; les glissements
    // comptent pour un effet dans le plafond de quatre.
    let events = [
        turn_ended(SOLO),
        PlayerEvent::LevelGained {
            player: SOLO,
            level: 2,
        },
        wounds_taken(),
        dummy_turn(5),
    ];
    let heard = cue_names(EXPLORATION, &events);
    assert_eq!(heard.len(), 8, "{heard:?}");
    for cue in [Cue::TurnEnd, Cue::LevelUp, Cue::Wound] {
        assert_eq!(heard.iter().filter(|&&heard| heard == cue).count(), 1);
    }
    assert_eq!(
        heard.iter().filter(|&&cue| cue == Cue::CardSlide).count(),
        5
    );
}

#[test]
fn dummy_announcement_slides_no_card() {
    // Spec #21, C12 : l'annonce de la fin de la manche ne retourne aucune carte.
    assert_eq!(
        cue_names(EXPLORATION, &[PlayerEvent::DummyAnnouncedEndOfRound]),
        Vec::<Cue>::new()
    );
}

// --- Spec #252 : fin du combat entre joueurs (C33) ---

#[test]
fn duel_end_jingle() {
    // Décision Q3 : à l'écran partagé, victoire s'il y a un vainqueur, échec pour un nul ; un seul
    // humain devant l'écran : victoire s'il a gagné, échec sinon.
    let (a, b) = (PlayerId(0), PlayerId(1));
    let cases = [
        (true, a, Some(b), Cue::CombatEnd),
        (true, a, None, Cue::CombatLost),
        (false, a, Some(a), Cue::CombatEnd),
        (false, a, Some(b), Cue::CombatLost),
        (false, a, None, Cue::CombatLost),
    ];
    for (shared, listener, winner, expected) in cases {
        let mut director = director();
        director.set_shared_screen(shared);
        director.set_listener(listener);
        let ended = PlayerEvent::DuelEnded { winner };
        let heard: Vec<Cue> = cues(&director.update(EXPLORATION, std::slice::from_ref(&ended)))
            .into_iter()
            .map(|(cue, _, _)| cue)
            .collect();
        assert_eq!(heard, vec![expected], "{shared} {winner:?}");
    }
}
