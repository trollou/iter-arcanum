//! État posé du combat entre joueurs (spec #194), partagé par les tests d'arcanum-core
//! (`combat_entre_joueurs`) et d'arcanum-ui : Conquête éclair à 2, Léa (A, Arythea) puis Sam
//! (B, Norowas), tactiques choisies ; figurines, mains et unités posées par des événements.

// Chaque crate de test n'en utilise qu'une partie.
#![allow(dead_code)]

use arcanum_core::{
    Action, ActionError, Artifact, BasicAction, BasicColor, CardId, CardPlay, CommonCard, DeedCard,
    DuelTarget, ElementPoints, Event, GameConfig, GameRngs, GameState, Hero, Hex, ManaColor, Offer,
    PlayerId, Scenario, SidewaysEffect, Tactic, TileId, TilePosition, Unit, UnitCard, apply,
    decide, legal_actions, new_game, pending_decision,
};

pub const A: PlayerId = PlayerId(0);

pub const B: PlayerId = PlayerId(1);

/// Une plaine voisine du portail, et une autre plaine voisine des deux.
pub const PLAIN: Hex = Hex::new(1, 0);

pub const PORTAL: Hex = Hex::new(0, 0);

pub const KEEP: Hex = Hex::new(7, -5);

pub fn attack_b() -> Action {
    Action::AttackPlayer { defender: B }
}

pub const NEAR_KEEP: Hex = Hex::new(6, -5);

/// Léa (Arythea) et Sam (Norowas), graine 7.
pub fn config(scenario: Scenario) -> GameConfig {
    GameConfig {
        heroes: vec![Hero::Arythea, Hero::Norowas],
        player_names: vec!["Léa".into(), "Sam".into()],
        seats: Vec::new(),
        ..GameConfig::solo(7, scenario, Hero::Arythea)
    }
}

pub fn start(scenario: Scenario) -> GameState {
    let config = config(scenario);
    let events = new_game(&config, &mut config.rngs());
    let state = events.iter().fold(GameState::default(), apply);
    choose_tactics(&state)
}

/// A prend Lève-tôt (1), B Planification (4) : A joue avant B.
pub fn choose_tactics(state: &GameState) -> GameState {
    let mut state = state.clone();
    while pending_tactic(&state) {
        let player = picker(&state);
        let wanted = if player == A {
            Tactic::EarlyBird
        } else {
            Tactic::Planning
        };
        state = act(&state, Action::ChooseTactic { tactic: wanted });
    }
    state
}

pub fn pending_tactic(state: &GameState) -> bool {
    legal_actions(state, picker(state))
        .iter()
        .any(|action| matches!(action, Action::ChooseTactic { .. }))
}

/// Le joueur qui doit choisir.
pub fn picker(state: &GameState) -> PlayerId {
    pending_decision(state).expect("une décision attend").player
}

pub fn events_of(state: &GameState, action: &Action) -> Vec<Event> {
    decide(state, picker(state), action, &mut GameRngs::new(0))
        .unwrap_or_else(|error| panic!("{action:?} doit être légale : {error:?}"))
}

pub fn act(state: &GameState, action: Action) -> GameState {
    events_of(state, &action).iter().fold(state.clone(), apply)
}

pub fn refused(state: &GameState, action: Action) {
    assert_eq!(
        decide(state, picker(state), &action, &mut GameRngs::new(0)),
        Err(ActionError::NotLegal),
        "{action:?} doit être refusée"
    );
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

pub fn legal(state: &GameState) -> Vec<Action> {
    legal_actions(state, picker(state))
}

/// P1 : B sur la plaine voisine du portail, A (au portail) y entre.
pub fn a_on_b() -> GameState {
    let state = start(Scenario::blitz_conquest());
    assert_eq!(picker(&state), A);
    let state = placed(&state, B, PLAIN);
    let state = move_points(&state, 2);
    act(&state, Action::MoveHero { to: PLAIN })
}

/// `card` posée dans la main de `player`, tirée de son deck s'il ne l'a pas déjà.
pub fn given(state: &GameState, player: PlayerId, action: BasicAction) -> (GameState, CardId) {
    let card = DeedCard::Basic(action);
    if let Some(&held) = state.hand(player).iter().find(|held| held.card() == card) {
        return (state.clone(), held);
    }
    let drawn = *state
        .deck(player)
        .iter()
        .find(|held| held.card() == card)
        .unwrap_or_else(|| panic!("{action:?} dans le deck de {player:?}"));
    (
        apply(
            state.clone(),
            &Event::CardDrawn {
                player,
                card: drawn,
            },
        ),
        drawn,
    )
}

/// La campagne 3 en 2A, sa forteresse conquise par B, B dedans ; A à côté, deck en main.
pub fn keep_of_b() -> GameState {
    keep_of_b_from(start(Scenario::blitz_conquest()))
}

/// Comme `keep_of_b`, à partir de la partie `state` déjà démarrée.
pub fn keep_of_b_from(state: GameState) -> GameState {
    let events = [
        Event::TileRevealed {
            tile: TileId::Countryside(3),
            position: TilePosition::from_lattice(2, 0),
        },
        Event::SiteConquered {
            player: B,
            hex: KEEP,
        },
    ];
    let state = events.iter().fold(state, apply);
    let state = placed(&placed(&state, A, NEAR_KEEP), B, KEEP);
    let deck = state.deck(A).to_vec();
    deck.into_iter().fold(state, |state, card| {
        apply(state, &Event::CardDrawn { player: A, card })
    })
}

pub const VILLAGE: Hex = Hex::new(5, -3);

pub const GLADE: Hex = Hex::new(0, -3);

/// État posé : la campagne 3 révélée, B sur `hex` (son tour d'avant fini là), A l'y rejoint et
/// l'attaque.
pub fn attacked_on(hex: Hex) -> GameState {
    attacked_on_from(keep_of_b(), hex)
}

/// A attaque B sur `hex`, à partir de la partie `state` posée par `keep_of_b_from`.
pub fn attacked_on_from(state: GameState, hex: Hex) -> GameState {
    let state = apply(placed(&state, B, hex), &Event::TurnEnded { player: B });
    let state = placed(&state, A, hex);
    act(&state, attack_b())
}

pub fn attend(full: bool) -> Action {
    Action::AttendDuel { full }
}

/// A attaque B sur `hex` ; B choisit sa défense.
pub fn duel_on(hex: Hex, full: bool) -> GameState {
    act(&attacked_on(hex), attend(full))
}

pub fn token(state: &GameState, player: PlayerId, color: BasicColor) -> GameState {
    apply(
        state.clone(),
        &Event::ManaTokenGained {
            player,
            color: ManaColor::Basic(color),
        },
    )
}

/// La carte `card` jouée par le joueur qui doit choisir, renforcée ou non, option `option`.
pub fn play_card(state: &GameState, card: CardId, strong: bool, option: u8) -> Option<Action> {
    legal(state).into_iter().find(|action| match action {
        Action::PlayCard {
            card: played,
            play: CardPlay::Basic { option: o, .. },
        } => !strong && *played == card && *o == option,
        Action::PlayCard {
            card: played,
            play: CardPlay::Strong { option: o, .. },
        } => strong && *played == card && *o == option,
        _ => false,
    })
}

pub fn played(state: &GameState, card: CardId, strong: bool, option: u8) -> GameState {
    let action = play_card(state, card, strong, option)
        .unwrap_or_else(|| panic!("{card:?} jouable ({strong}, {option})"));
    act(state, action)
}

pub fn physical(amount: u32) -> ElementPoints {
    ElementPoints {
        physical: amount,
        ..ElementPoints::default()
    }
}

/// B (défenseur complet) attaque le premier avec Célérité renforcée (Attaque à distance 3), payée
/// d'un jeton blanc, et valide.
pub fn b_ranged_three() -> GameState {
    let state = token(&duel_on(PLAIN, true), B, BasicColor::White);
    let (state, swiftness) = given(&state, B, BasicAction::Swiftness);
    let state = played(&state, swiftness, true, 0);
    let events = events_of(&state, &Action::DeclareDuelAttack);
    assert_eq!(
        events.first(),
        Some(&Event::DuelAttackDeclared {
            attacker: B,
            points: physical(3),
        })
    );
    events.iter().fold(state, apply)
}

pub fn assign(target: DuelTarget) -> Action {
    Action::AssignDuelDamage { target }
}

/// À distance, A pare l'Attaque à distance 3 de B avec `block` points de Détermination (0 ou 2) :
/// B assigne les dégâts restants.
pub fn b_hits_a(block: bool) -> GameState {
    let mut state = b_ranged_three();
    if block {
        let (blocked, determination) = given(&state, A, BasicAction::Determination);
        state = played(&blocked, determination, false, 1);
    }
    act(&state, Action::DeclareDuelBlock)
}

/// État posé : l'unité mise sur le dessus de sa pioche, dans l'offre, puis recrutée gratuitement.
pub fn recruited(state: &GameState, player: PlayerId, unit: UnitCard) -> GameState {
    let card = CommonCard::Unit(unit);
    let deck = card.deck();
    let mut order: Vec<CommonCard> = state.common_deck(deck).to_vec();
    order.retain(|other| *other != card);
    order.insert(0, card);
    [
        Event::CommonDeckShuffled { deck, order },
        Event::OfferCardDealt {
            offer: Offer::Units,
            card,
        },
        Event::UnitRecruited {
            player,
            unit,
            cost: 0,
        },
    ]
    .iter()
    .fold(state.clone(), apply)
}

/// En mêlée, A attaque B de 8 (Rage renforcée 4, Polyvalence 2, deux cartes de côté) ; B ne pare
/// pas : A assigne 8 dégâts.
pub fn a_melee_eight(state: GameState) -> GameState {
    a_melee(state, 2)
}

/// En mêlée, A attaque B de 6 plus `sideways` cartes de côté ; B ne pare pas.
pub fn a_melee(state: GameState, sideways: usize) -> GameState {
    let state = act(&state, Action::PassDuelAttack);
    let state = act(&state, Action::PassDuelAttack);
    assert_eq!(picker(&state), A);
    let state = token(&state, A, BasicColor::Red);
    let (state, rage) = given(&state, A, BasicAction::Rage);
    let (state, versatility) = given(&state, A, BasicAction::BattleVersatility);
    let state = played(&state, rage, true, 0);
    let mut state = played(&state, versatility, false, 0);
    for _ in 0..sideways {
        let sideways = legal(&state)
            .into_iter()
            .find(|action| {
                matches!(
                    action,
                    Action::PlayCard {
                        play: CardPlay::Sideways(SidewaysEffect::Attack),
                        ..
                    }
                )
            })
            .expect("une carte de côté");
        state = act(&state, sideways);
    }
    let state = act(&state, Action::DeclareDuelAttack);
    act(&state, Action::DeclareDuelBlock)
}

/// La mêlée commence, A attaque (deux passes à distance).
pub fn melee(state: GameState) -> GameState {
    let state = act(&state, Action::PassDuelAttack);
    act(&state, Action::PassDuelAttack)
}

pub fn ruby_ring() -> CardId {
    CardId::new(DeedCard::Artifact(Artifact::RubyRing), 1)
}

pub fn banner() -> CardId {
    CardId::new(DeedCard::Artifact(Artifact::BannerOfProtection), 1)
}

/// État posé : l'Anneau de rubis dans la défausse de B, la Bannière de protection sur ses
/// Paysans (armure 3 + 1) ; A attaque de 9 en mêlée.
pub fn b_with_artifacts() -> (UnitCard, GameState) {
    let peasants = UnitCard::new(Unit::Peasants, 1);
    let state = recruited(&duel_on(PLAIN, true), B, peasants);
    let state = [
        Event::CardDrawn {
            player: B,
            card: ruby_ring(),
        },
        Event::CardDiscarded {
            player: B,
            card: ruby_ring(),
        },
        Event::CardDrawn {
            player: B,
            card: banner(),
        },
        Event::BannerAssigned {
            player: B,
            card: banner(),
            unit: peasants,
        },
    ]
    .iter()
    .fold(state, apply);
    (peasants, a_melee(state, 3))
}

/// État posé : la Gloire et le niveau de `player`.
pub fn progressed(state: &GameState, player: PlayerId, fame: u32, level: u8) -> GameState {
    let mut events = vec![Event::EnemiesDefeated {
        player,
        enemies: Vec::new(),
        fame,
    }];
    events.extend((2..=level).map(|level| Event::LevelGained { player, level }));
    events.iter().fold(state.clone(), apply)
}

pub fn end_turn(state: &GameState) -> Action {
    legal(state)
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { .. }))
        .expect("finir le tour")
}

pub mod effets;
