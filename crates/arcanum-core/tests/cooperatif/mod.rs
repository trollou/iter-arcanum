//! État posé de l'assaut coopératif (spec #197), partagé par les tests d'arcanum-core
//! (`assaut_cooperatif`) et d'arcanum-ui : Coopération totale à 2 ou 3, la cité bleue de niveau 5
//! posée par événements, les figurines voisines. Le crate de test déclare aussi `mod arene`.
//!
//! Joueurs : Léa (Arythea, `LEA`), Sam (Tovak, `SAM`), Max (Goldyx, `MAX`) ; le fantôme est
//! Norowas.

// Chaque crate de test n'en utilise qu'une partie.
#![allow(dead_code)]

use arcanum_core::{
    Action, BasicColor, CardPlay, EnemyColor, Event, GameConfig, GameContent, GameRngs, GameState,
    Hero, Hex, PlayerId, Scenario, SidewaysEffect, Tactic, TileId, apply, decide, legal_actions,
    new_game, pending_decision,
};

use crate::arene::{CITY, CITY_POSITION, KEEP_POSITION, NEAR_CITY, RIGHT_HALF, wound};

pub const LEA: PlayerId = PlayerId(0);

pub const SAM: PlayerId = PlayerId(1);

pub const MAX: PlayerId = PlayerId(2);

pub const HEROES: [Hero; 3] = [Hero::Arythea, Hero::Tovak, Hero::Goldyx];

/// Les cases voisines de la cité où poser Sam et Max (forêt, monastère) ; Léa sur `NEAR_CITY`.
pub const SAM_HEX: Hex = Hex::new(4, -6);

pub const MAX_HEX: Hex = Hex::new(5, -6);

/// Une case loin de la cité : le portail.
pub const FAR: Hex = Hex::ORIGIN;

pub const GARRISON: [EnemyColor; 3] = [EnemyColor::Violet, EnemyColor::Violet, EnemyColor::White];

pub fn config(scenario: Scenario, players: usize) -> GameConfig {
    GameConfig {
        heroes: HEROES[..players].to_vec(),
        player_names: ["Léa", "Sam", "Max"][..players]
            .iter()
            .map(|name| name.to_string())
            .collect(),
        seats: Vec::new(),
        ..GameConfig::solo(7, scenario, Hero::Arythea)
    }
}

pub fn start(scenario: Scenario, players: usize) -> GameState {
    let config = config(scenario, players);
    new_game(&config, &mut config.rngs())
        .iter()
        .fold(GameState::default(), apply)
}

/// Le joueur qui doit choisir.
pub fn picker(state: &GameState) -> PlayerId {
    pending_decision(state).expect("une décision attend").player
}

pub fn events_of(state: &GameState, action: &Action) -> Vec<Event> {
    events_seeded(state, action, 0)
}

pub fn events_seeded(state: &GameState, action: &Action, seed: u64) -> Vec<Event> {
    decide(state, picker(state), action, &mut GameRngs::new(seed))
        .unwrap_or_else(|error| panic!("{action:?} doit être légale : {error:?}"))
}

pub fn act(state: &GameState, action: Action) -> GameState {
    events_of(state, &action).iter().fold(state.clone(), apply)
}

pub fn refused(state: &GameState, player: PlayerId, action: &Action) -> bool {
    decide(state, player, action, &mut GameRngs::new(0)).is_err()
}

/// `player` prend `tactic`, et passe le choix qui suit Faux départ sans défausser.
pub fn take(state: &GameState, player: PlayerId, tactic: Tactic) -> GameState {
    assert_eq!(picker(state), player, "{tactic:?}");
    let state = act(state, Action::ChooseTactic { tactic });
    if tactic == Tactic::Rethink {
        act(&state, Action::RethinkDiscard { cards: Vec::new() })
    } else {
        state
    }
}

/// État posé : la figurine de `player` sur `to`.
pub fn placed(state: &GameState, player: PlayerId, to: Hex) -> GameState {
    let from = state.figure(player).expect("figurine");
    apply(
        state.clone(),
        &Event::HeroMoved {
            player,
            from,
            to,
            cost: 0,
        },
    )
}

/// La cité bleue de niveau 5 posée, avec les défenseurs du dessus des piles `defenders`, face
/// visible.
pub fn with_city(state: GameState, defenders: &[EnemyColor]) -> GameState {
    with_city_of(state, BasicColor::Blue, 5, defenders)
}

/// Comme `with_city`, d'une couleur et d'un niveau donnés (spec #274 : cité verte de niveau 3).
pub fn with_city_of(
    state: GameState,
    color: BasicColor,
    level: u8,
    defenders: &[EnemyColor],
) -> GameState {
    assert!(
        state.map().space(CITY).is_none(),
        "emplacement de la cité libre"
    );
    let mut state = [
        Event::TileRevealed {
            tile: TileId::Core(6),
            position: CITY_POSITION,
        },
        Event::CityPlaced {
            hex: CITY,
            color,
            level,
        },
    ]
    .iter()
    .fold(state, apply);
    // Tous posés face cachée, puis retournés (la pose demande une case libre ou face cachée).
    let mut tokens = Vec::new();
    for &color in defenders {
        let token = state.enemy_pile(color)[0];
        state = apply(state, &Event::DefenderPlaced { token, hex: CITY });
        tokens.push(token);
    }
    for token in tokens {
        state = apply(state, &Event::EnemyTokenRevealed { hex: CITY, token });
    }
    state
}

/// Coopération totale à 2, le fantôme Planification (4), Léa Lève-tôt (1) puis Sam Départ
/// flamboyant (5) : au tour de Léa, Léa et Sam voisins de la cité.
pub fn two_with(defenders: &[EnemyColor]) -> GameState {
    let state = start(Scenario::full_cooperation(), 2);
    let state = apply(
        state,
        &Event::DummyTacticDrawn {
            tactic: Tactic::Planning,
        },
    );
    let state = take(&state, SAM, Tactic::GreatStart);
    let state = take(&state, LEA, Tactic::EarlyBird);
    assert_eq!(picker(&state), LEA);
    let state = with_city(state, defenders);
    placed(&placed(&state, LEA, NEAR_CITY), SAM, SAM_HEX)
}

pub fn two() -> GameState {
    two_with(&GARRISON)
}

/// Coopération totale à 3, l'ordre de C8 de la spec #198 : Léa (Lève-tôt, 1), Max (Faux départ,
/// 2), le fantôme (Planification, 4), Sam (Départ flamboyant, 5) ; au tour de Léa, les trois
/// voisins de la cité.
pub fn three_at_lea() -> GameState {
    let state = start(Scenario::full_cooperation(), 3);
    let state = apply(
        state,
        &Event::DummyTacticDrawn {
            tactic: Tactic::Planning,
        },
    );
    let state = take(&state, MAX, Tactic::Rethink);
    let state = take(&state, SAM, Tactic::GreatStart);
    let state = take(&state, LEA, Tactic::EarlyBird);
    assert_eq!(picker(&state), LEA);
    let state = with_city(state, &GARRISON);
    let state = placed(&state, LEA, NEAR_CITY);
    placed(&placed(&state, SAM, SAM_HEX), MAX, MAX_HEX)
}

/// Le joueur dont c'est le tour joue des cartes de côté jusqu'à pouvoir finir son tour, et le
/// finit.
pub fn end_turn(state: &GameState) -> GameState {
    let mut state = state.clone();
    loop {
        let legal = legal_actions(&state, picker(&state));
        if let Some(end) = legal
            .iter()
            .find(|action| matches!(action, Action::EndTurn { .. }))
        {
            return act(&state, end.clone());
        }
        let next = legal
            .iter()
            .find(|action| {
                matches!(
                    action,
                    Action::PlayCard {
                        play: CardPlay::Sideways(_),
                        ..
                    }
                )
            })
            .unwrap_or_else(|| panic!("une carte à jouer de côté : {legal:?}"))
            .clone();
        state = act(&state, next);
    }
}

/// `three_at_lea`, au tour de Max (Léa a joué).
pub fn three() -> GameState {
    let state = end_turn(&three_at_lea());
    assert_eq!(picker(&state), MAX);
    state
}

pub fn propose(shares: &[(PlayerId, u8)]) -> Action {
    Action::ProposeCooperativeAssault {
        city: CITY,
        shares: shares.to_vec(),
    }
}

/// Les propositions légales de `player`.
pub fn proposals(state: &GameState, player: PlayerId) -> Vec<Action> {
    legal_actions(state, player)
        .into_iter()
        .filter(|action| matches!(action, Action::ProposeCooperativeAssault { .. }))
        .collect()
}

/// Le joueur dont c'est le tour joue `count` cartes de côté pour le déplacement.
pub fn move_points(state: &GameState, count: usize) -> GameState {
    let player = picker(state);
    let cards: Vec<_> = state.hand(player).iter().take(count).copied().collect();
    cards.into_iter().fold(state.clone(), |state, card| {
        act(
            &state,
            Action::PlayCard {
                card,
                play: CardPlay::Sideways(SidewaysEffect::Move),
            },
        )
    })
}

/// État posé : la main de `player` défaussée, remplacée par deux Blessures.
pub fn wounds_only(state: &GameState, player: PlayerId) -> GameState {
    let hand = state.hand(player).to_vec();
    let state = hand.into_iter().fold(state.clone(), |state, card| {
        apply(state, &Event::CardDiscarded { player, card })
    });
    apply(
        state,
        &Event::DuelWoundsTaken {
            player,
            wounds: vec![wound(1), wound(2)],
        },
    )
}

pub const ACCEPT: Action = Action::AnswerCooperativeAssault { accept: true };

pub const REFUSE: Action = Action::AnswerCooperativeAssault { accept: false };

/// À 3, au tour de Max : il propose un ennemi à chacun.
pub fn proposed_by_max() -> GameState {
    act(&three(), propose(&[(MAX, 1), (SAM, 1), (LEA, 1)]))
}

/// À 2 : Léa propose (Léa 2, Sam 1), Sam accepte ; la décision est à Léa.
pub fn accepted_two() -> GameState {
    let state = act(&two(), propose(&[(LEA, 2), (SAM, 1)]));
    let state = act(&state, ACCEPT);
    assert_eq!(picker(&state), LEA);
    state
}

pub fn share_of(state: &GameState, player: PlayerId) -> Vec<arcanum_core::EnemyToken> {
    state
        .cooperative_assault()
        .expect("assaut coopératif")
        .enemies_of(player)
        .to_vec()
}

/// Le participant en cours joue deux cartes de côté et entre dans la cité.
pub fn enter(state: &GameState) -> GameState {
    act(&move_points(state, 2), Action::MoveHero { to: CITY })
}

/// Le participant en cours entre, engage le combat, vainc les ennemis de son combat retenus par
/// `defeat` (posé en phase d'attaque, sans Gloire) et finit le combat.
pub fn fight(
    state: &GameState,
    defeat: impl Fn(&arcanum_core::CombatEnemy) -> bool,
) -> (Vec<Event>, GameState) {
    fight_with_fame(state, defeat, 0)
}

/// Comme `fight`, avec `fame` Gloire pour les ennemis vaincus (spec #274 : Gloire de ligne).
pub fn fight_with_fame(
    state: &GameState,
    defeat: impl Fn(&arcanum_core::CombatEnemy) -> bool,
    fame: u32,
) -> (Vec<Event>, GameState) {
    let player = picker(state);
    let state = act(&enter(state), Action::StartCombat);
    let state = apply(
        state,
        &Event::CombatPhaseStarted {
            player,
            phase: arcanum_core::CombatPhase::Attack,
        },
    );
    let beaten: Vec<_> = state
        .combat(player)
        .expect("combat")
        .enemies
        .iter()
        .filter(|enemy| defeat(enemy))
        .map(|enemy| enemy.token)
        .collect();
    let state = beaten.into_iter().fold(state, |state, token| {
        apply(
            state,
            &Event::EnemiesDefeated {
                player,
                enemies: vec![token],
                fame,
            },
        )
    });
    let events = events_of(&state, &Action::EndCombat);
    let state = events.iter().fold(state, apply);
    (events, state)
}

/// Vainc toute sa part (et ses ennemis errants).
pub fn fight_all(state: &GameState) -> (Vec<Event>, GameState) {
    fight(state, |_| true)
}

/// `accepted_two`, le combat de Léa fini, sa part vaincue : la décision est à Sam.
pub fn sam_to_attack() -> GameState {
    let (_, state) = fight_all(&accepted_two());
    assert_eq!(picker(&state), SAM);
    state
}

/// `end_turn`, avec les événements de la fin du tour.
pub fn end_turn_events(state: &GameState) -> (Vec<Event>, GameState) {
    let mut state = state.clone();
    loop {
        let legal = legal_actions(&state, picker(&state));
        if let Some(end) = legal
            .iter()
            .find(|action| matches!(action, Action::EndTurn { .. }))
        {
            let events = events_of(&state, end);
            let after = events.iter().fold(state, apply);
            return (events, after);
        }
        let next = legal
            .iter()
            .find(|action| {
                matches!(
                    action,
                    Action::PlayCard {
                        play: CardPlay::Sideways(_),
                        ..
                    }
                )
            })
            .unwrap_or_else(|| panic!("une carte à jouer de côté : {legal:?}"))
            .clone();
        state = act(&state, next);
    }
}

// --- Conquêtes (spec #274) ---

pub const GARRISON_3: [EnemyColor; 3] = [EnemyColor::Grey, EnemyColor::Grey, EnemyColor::Brown];

/// `scenario` à `players` joueurs, tactiques prises (Léa 1, Max 2, Sam 5), la cité de `level`
/// posée, les héros voisins ; au tour de Léa.
pub fn conquest(scenario: Scenario, players: usize, level: u8) -> GameState {
    let mut state = start(scenario, players);
    for _ in 0..players {
        let tactic = match picker(&state) {
            LEA => Tactic::EarlyBird,
            MAX => Tactic::Rethink,
            _ => Tactic::GreatStart,
        };
        state = take(&state, picker(&state), tactic);
    }
    assert_eq!(picker(&state), LEA);
    let state = with_city_of(state, BasicColor::Green, level, &GARRISON_3);
    let state = placed(&state, LEA, NEAR_CITY);
    let state = placed(&state, SAM, SAM_HEX);
    if players == 3 {
        placed(&state, MAX, MAX_HEX)
    } else {
        state
    }
}

// --- Proposer de loin (spec #273) ---

/// Le village à deux cases de la cité, d'où Léa propose de loin.
pub const REMOTE_VILLAGE: Hex = Hex::new(2, -3);

pub fn spell(spell: arcanum_core::Spell) -> arcanum_core::CardId {
    arcanum_core::CardId::new(arcanum_core::DeedCard::Spell(spell), 1)
}

pub fn underground() -> arcanum_core::CardId {
    spell(arcanum_core::Spell::UndergroundTravel)
}

/// État posé : `cards` en main de `player`, en plus.
pub fn holding(state: GameState, player: PlayerId, cards: &[arcanum_core::CardId]) -> GameState {
    apply(
        state,
        &Event::DuelWoundsTaken {
            player,
            wounds: cards.to_vec(),
        },
    )
}

/// État posé : un cristal de `color`.
pub fn with_crystal(state: GameState, player: PlayerId, color: BasicColor) -> GameState {
    apply(state, &Event::CrystalGained { player, color })
}

/// État posé : un jeton de mana noir.
pub fn with_black_token(state: GameState, player: PlayerId) -> GameState {
    let color = arcanum_core::ManaColor::Black;
    apply(state, &Event::ManaTokenGained { player, color })
}

/// De quoi lancer Attaque souterraine de nuit : le sort, un cristal vert et un jeton noir.
pub fn armed(state: GameState, player: PlayerId) -> GameState {
    let state = holding(state, player, &[underground()]);
    with_black_token(with_crystal(state, player, BasicColor::Green), player)
}

/// Coopération totale à `players`, de nuit (posée avant le choix des tactiques), au tour de Léa ; la
/// cité et les héros comme dans `two` et `three_at_lea`. La Source n'a pas de dé noir.
pub fn by_night(players: usize) -> GameState {
    let mut state = [
        Event::RoundStarted {
            round: 2,
            time_of_day: arcanum_core::TimeOfDay::Night,
        },
        Event::DummyTacticDrawn {
            tactic: Tactic::LongNight,
        },
    ]
    .iter()
    .fold(start(Scenario::full_cooperation(), players), apply);
    for _ in 0..players {
        let tactic = match picker(&state) {
            LEA => Tactic::FromTheDusk,
            SAM => Tactic::ManaSearch,
            _ => Tactic::MidnightMeditation,
        };
        state = take(&state, picker(&state), tactic);
    }
    assert_eq!(picker(&state), LEA);
    assert!(!state.source().contains(&arcanum_core::ManaColor::Black));
    let state = with_city(state, &GARRISON);
    let state = placed(&placed(&state, LEA, NEAR_CITY), SAM, SAM_HEX);
    if players == 3 {
        placed(&state, MAX, MAX_HEX)
    } else {
        state
    }
}

/// `two`, de nuit.
pub fn two_by_night() -> GameState {
    by_night(2)
}

/// Léa au village, à deux cases de la cité, de nuit, prête à lancer Attaque souterraine ; Sam voisin.
pub fn remote() -> GameState {
    armed(placed(&two_by_night(), LEA, REMOTE_VILLAGE), LEA)
}

/// `remote`, la proposition de Léa (Léa 2, Sam 1) acceptée : à Léa d'entrer.
pub fn remote_accepted() -> GameState {
    let state = act(&remote(), propose(&[(LEA, 2), (SAM, 1)]));
    act(&state, ACCEPT)
}

/// Les sorts et compétences légaux qui déplacent `player`, avec leur arrivée.
pub fn flights(state: &GameState, player: PlayerId) -> Vec<(Hex, Action)> {
    legal_actions(state, player)
        .into_iter()
        .filter_map(|action| {
            let to = match &action {
                Action::PlayCard {
                    play: CardPlay::Cast { targets, .. },
                    ..
                } => targets.destination,
                Action::UseSkill {
                    target: Some(arcanum_core::SkillTarget::Space(to)),
                    ..
                } => Some(*to),
                _ => None,
            };
            to.map(|to| (to, action))
        })
        .collect()
}

/// Le participant en cours lance Attaque souterraine vers la cité.
pub fn enter_by_spell(state: &GameState) -> GameState {
    let (_, cast) = flights(state, picker(state))
        .into_iter()
        .find(|(to, _)| *to == CITY)
        .expect("Attaque souterraine vers la cité");
    act(state, cast)
}

/// Lance l'effet de base de Distorsion spatiale, payé d'un cristal bleu.
pub fn bend_space(state: &GameState) -> GameState {
    let bending = spell(arcanum_core::Spell::SpaceBending);
    let cast = legal_actions(state, picker(state))
        .into_iter()
        .find(|action| {
            matches!(action, Action::PlayCard { card, play: CardPlay::Cast { black: None, .. } }
                if *card == bending)
        })
        .expect("Distorsion spatiale");
    act(state, cast)
}

/// `magic_talent_with` une Marche, verte comme Voyage souterrain.
pub fn remote_with_magic_talent() -> GameState {
    magic_talent_with(arcanum_core::BasicAction::March)
}

/// Léa au village, de nuit, le mana prêt, Voyage souterrain et Ailes du vent dans l'offre de sorts ;
/// elle vient de jouer Don pour la magie en défaussant `discarded`.
pub fn magic_talent_with(discarded: arcanum_core::BasicAction) -> GameState {
    let talent = arcanum_core::DeedCard::Advanced(arcanum_core::AdvancedAction::MagicTalent);
    let talent = arcanum_core::CardId::new(talent, 1);
    let discarded = crate::arene::card(discarded, 9);
    let state = placed(&two_by_night(), LEA, REMOTE_VILLAGE);
    let state = holding(state, LEA, &[talent, discarded]);
    let state = with_black_token(with_crystal(state, LEA, BasicColor::Green), LEA);
    let state =
        crate::arene::spell_offer(&[underground(), spell(arcanum_core::Spell::WingsOfWind)])
            .iter()
            .fold(state, apply);
    assert!(proposals(&state, LEA).is_empty());
    let play = CardPlay::Basic {
        option: 0,
        discard: Some(discarded),
        mana: None,
        with: None,
        gain: None,
        die: None,
    };
    act(&state, Action::PlayCard { card: talent, play })
}

/// La seconde cité de `two_cities`, d'une tuile voisine de celle de `CITY`.
pub const OTHER_CITY: Hex = Hex::new(2, -6);

/// À trois, de nuit : Léa à côté de `CITY` avec Sam, prête à lancer Attaque souterraine vers
/// `OTHER_CITY` (rouge, niveau 5, deux défenseurs), à trois cases d'elle ; Max à côté de celle-ci.
pub fn two_cities() -> GameState {
    let mut state = [
        Event::TileRevealed {
            tile: TileId::Core(8),
            position: arcanum_core::TilePosition::from_lattice(0, 2),
        },
        Event::CityPlaced {
            hex: OTHER_CITY,
            color: BasicColor::Red,
            level: 5,
        },
    ]
    .iter()
    .fold(armed(by_night(3), LEA), apply);
    for _ in 0..2 {
        let token = state.enemy_pile(EnemyColor::Violet)[0];
        let hex = OTHER_CITY;
        state = apply(state, &Event::DefenderPlaced { token, hex });
    }
    placed(&state, MAX, Hex::new(2, -5))
}

/// Une Mégapole bleue et verte (4 + 4) ajoutée à l'état : sa garnison, face visible, `Grey, Violet,
/// White` à gauche et `Grey, Brown, White` à droite, avec une tuile de plus à l'est.
pub fn with_megapolis(mut state: GameState) -> GameState {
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
pub fn megapolis_cooperation(sam: Hex) -> GameState {
    let scenario = Scenario::blitz_cooperation()
        .with_megapolis(8)
        .expect("deux cités");
    let state = apply(
        start(scenario, 2),
        &Event::DummyTacticDrawn {
            tactic: Tactic::Planning,
        },
    );
    let state = take(&state, SAM, Tactic::GreatStart);
    let state = take(&state, LEA, Tactic::EarlyBird);
    let state = with_megapolis(state);
    placed(&placed(&state, LEA, NEAR_CITY), SAM, sam)
}
