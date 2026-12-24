//! État posé des effets contre les autres joueurs (spec #206), partagé par les fichiers
//! `competition_*` : Conquête éclair avec interactions, A, B, C, D (Arythea, Norowas, Goldyx,
//! Tovak) dans l'ordre du tour, tactiques choisies, tour de A ; mains, jetons, cristaux et figurines
//! posés par des événements.

// Chaque crate de test n'en utilise qu'une partie.
#![allow(dead_code)]

use arcanum_core::{
    Action, AdvancedAction, BasicAction, BasicColor, CardId, CardPlay, CommonCard, DeedCard, Event,
    GameConfig, GameRngs, GameState, Hero, Hex, ManaColor, Offer, PlayerId, RivalSource, Scenario,
    SidewaysEffect, Skill, SkillState, SkillTarget, Spell, Tactic, TimeOfDay, Unit, UnitCard,
    apply, decide, legal_actions, new_game, pending_decision,
};

pub const A: PlayerId = PlayerId(0);
pub const B: PlayerId = PlayerId(1);
pub const C: PlayerId = PlayerId(2);
pub const D: PlayerId = PlayerId(3);

pub const RED: ManaColor = ManaColor::Basic(BasicColor::Red);
pub const BLUE: ManaColor = ManaColor::Basic(BasicColor::Blue);
pub const GREEN: ManaColor = ManaColor::Basic(BasicColor::Green);
pub const WHITE: ManaColor = ManaColor::Basic(BasicColor::White);
pub const GOLD: ManaColor = ManaColor::Gold;
pub const BLACK: ManaColor = ManaColor::Black;

pub fn config(scenario: Scenario, players: usize) -> GameConfig {
    GameConfig {
        heroes: [Hero::Arythea, Hero::Norowas, Hero::Goldyx, Hero::Tovak][..players].to_vec(),
        ..GameConfig::solo(7, scenario, Hero::Arythea)
    }
}

/// La mise en place seule.
pub fn set_up(scenario: Scenario, players: usize) -> GameState {
    let config = config(scenario, players);
    new_game(&config, &mut config.rngs())
        .iter()
        .fold(GameState::default(), apply)
}

pub fn with_tactics(mut state: GameState) -> GameState {
    let night = state.time_of_day() == TimeOfDay::Night;
    let tactics = if night {
        [
            Tactic::FromTheDusk,
            Tactic::LongNight,
            Tactic::ManaSearch,
            Tactic::MidnightMeditation,
        ]
    } else {
        [
            Tactic::EarlyBird,
            Tactic::Planning,
            Tactic::GreatStart,
            Tactic::TheRightMoment,
        ]
    };
    while legal(&state)
        .iter()
        .any(|action| matches!(action, Action::ChooseTactic { .. }))
    {
        let tactic = tactics[usize::from(picker(&state).0)];
        state = act(&state, Action::ChooseTactic { tactic });
    }
    assert_eq!(picker(&state), A);
    state
}

pub fn blitz() -> Scenario {
    Scenario::blitz_conquest().with_interactions()
}

/// Le premier tour de A, de jour, à `players` joueurs.
pub fn day(players: usize) -> GameState {
    with_tactics(set_up(blitz(), players))
}

/// Le premier tour de A, de nuit (manche 2).
pub fn night(players: usize) -> GameState {
    let events = [
        Event::RoundEnded { round: 1 },
        Event::RoundStarted {
            round: 2,
            time_of_day: TimeOfDay::Night,
        },
    ];
    with_tactics(events.iter().fold(day(players), apply))
}

/// Le joueur qui doit choisir.
pub fn picker(state: &GameState) -> PlayerId {
    pending_decision(state).expect("une décision attend").player
}

pub fn legal(state: &GameState) -> Vec<Action> {
    legal_actions(state, picker(state))
}

#[track_caller]
pub fn events_of(state: &GameState, action: &Action) -> Vec<Event> {
    events_seeded(state, action, 0)
}

#[track_caller]
pub fn events_seeded(state: &GameState, action: &Action, seed: u64) -> Vec<Event> {
    decide(state, picker(state), action, &mut GameRngs::new(seed))
        .unwrap_or_else(|error| panic!("{action:?} doit être légale : {error:?}"))
}

pub fn after(state: &GameState, events: &[Event]) -> GameState {
    events.iter().fold(state.clone(), apply)
}

#[track_caller]
pub fn act(state: &GameState, action: Action) -> GameState {
    after(state, &events_of(state, &action))
}

/// Le joueur qui doit choisir finit son tour, après des cartes jouées de côté tant qu'il le faut.
pub fn pass_events(state: &GameState) -> (Vec<Event>, GameState) {
    let mut state = state.clone();
    loop {
        let legal = legal(&state);
        if let Some(end) = legal
            .iter()
            .find(|action| matches!(action, Action::EndTurn { .. }))
        {
            let events = events_of(&state, end);
            let state = after(&state, &events);
            return (events, state);
        }
        let sideways = legal
            .iter()
            .find(|action| {
                matches!(
                    action,
                    Action::PlayCard {
                        play: CardPlay::Sideways(SidewaysEffect::Move),
                        ..
                    }
                )
            })
            .unwrap_or_else(|| panic!("ni fin de tour ni carte de côté : {legal:?}"));
        state = act(&state, sideways.clone());
    }
}

pub fn pass(state: &GameState) -> GameState {
    pass_events(state).1
}

/// Les tours finissent un à un jusqu'à celui de `player` (après au moins une fin de tour).
pub fn until(state: &GameState, player: PlayerId) -> GameState {
    let mut state = pass(state);
    for _ in 0..8 {
        if picker(&state) == player {
            return state;
        }
        state = pass(&state);
    }
    panic!("le tour de {player:?} n'arrive pas");
}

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

/// La main de `player` devient exactement `cards`.
pub fn with_hand(state: &GameState, player: PlayerId, cards: &[CardId]) -> GameState {
    let discarded = state.hand(player).to_vec();
    let state = discarded.into_iter().fold(state.clone(), |state, card| {
        apply(state, &Event::CardDiscarded { player, card })
    });
    cards.iter().fold(state, |state, &card| {
        apply(state, &Event::CardDrawn { player, card })
    })
}

pub fn tokens(state: &GameState, player: PlayerId, colors: &[ManaColor]) -> GameState {
    colors.iter().fold(state.clone(), |state, &color| {
        apply(state, &Event::ManaTokenGained { player, color })
    })
}

pub fn crystals(state: &GameState, player: PlayerId, colors: &[BasicColor]) -> GameState {
    colors.iter().fold(state.clone(), |state, &color| {
        apply(state, &Event::CrystalGained { player, color })
    })
}

pub fn source(state: &GameState, dice: &[ManaColor]) -> GameState {
    apply(
        state.clone(),
        &Event::SourceRolled {
            dice: dice.to_vec(),
        },
    )
}

pub fn announced(state: &GameState, player: PlayerId) -> GameState {
    apply(state.clone(), &Event::EndOfRoundAnnounced { player })
}

pub fn basic(action: BasicAction, copy: u16) -> CardId {
    CardId::new(DeedCard::Basic(action), copy)
}

pub fn advanced(action: AdvancedAction) -> CardId {
    CardId::new(DeedCard::Advanced(action), 1)
}

pub fn spell(spell: Spell) -> CardId {
    CardId::new(DeedCard::Spell(spell), 1)
}

pub fn wound(copy: u16) -> CardId {
    CardId::new(DeedCard::Wound, copy)
}

pub fn wounds(state: &GameState, player: PlayerId) -> usize {
    state
        .hand(player)
        .iter()
        .filter(|card| card.card().is_wound())
        .count()
}

// --- Compétences ---

pub fn owning(state: &GameState, player: PlayerId, skill: Skill) -> GameState {
    apply(state.clone(), &Event::SkillGained { player, skill })
}

pub fn skill_state(state: &GameState, player: PlayerId, skill: Skill) -> Option<SkillState> {
    state
        .skills(player)
        .iter()
        .find(|owned| owned.skill == skill)
        .map(|owned| owned.state)
}

pub fn skill_uses(state: &GameState, skill: Skill) -> Vec<Action> {
    legal(state)
        .into_iter()
        .filter(|action| matches!(action, Action::UseSkill { skill: used, .. } if *used == skill))
        .collect()
}

pub fn use_skill(skill: Skill, option: u8, target: Option<SkillTarget>) -> Action {
    Action::UseSkill {
        skill,
        option,
        unit: None,
        target,
    }
}

/// Le joueur dont c'est le tour gagne `skill` et l'utilise, sur `target`.
#[track_caller]
pub fn using(state: &GameState, skill: Skill, target: Option<SkillTarget>) -> GameState {
    let state = owning(state, picker(state), skill);
    act(&state, use_skill(skill, 0, target))
}

/// Mana imposé de A, de cette couleur.
#[track_caller]
pub fn exploiting(state: &GameState, color: ManaColor) -> GameState {
    using(state, Skill::ManaExploit, Some(SkillTarget::Color(color)))
}

pub fn exploit_wound(to: PlayerId, color: ManaColor) -> Event {
    Event::WoundGiven {
        from: A,
        to,
        source: RivalSource::Skill(Skill::ManaExploit),
        payment: Some(color),
    }
}

/// Les Blessures données par les autres dans `events`.
pub fn given_wounds(events: &[Event]) -> Vec<Event> {
    events
        .iter()
        .filter(|event| matches!(event, Event::WoundGiven { .. }))
        .cloned()
        .collect()
}

// --- Cartes ---

/// Les façons de jouer `card` pour son effet, renforcé ou non.
pub fn plays(state: &GameState, card: CardId, strong: bool) -> Vec<Action> {
    legal(state)
        .into_iter()
        .filter(|action| match action {
            Action::PlayCard { card: played, play }
            | Action::PlayCardOnUnit {
                card: played, play, ..
            } => {
                *played == card
                    && play.is_strong() == strong
                    && !matches!(play, CardPlay::Sideways(_) | CardPlay::SidewaysSkill { .. })
            }
            _ => false,
        })
        .collect()
}

/// L'effet renforcé de `card`, première option, payé comme `paid` l'accepte.
#[track_caller]
pub fn strong_paid(state: &GameState, card: CardId, mana: arcanum_core::ManaPayment) -> Action {
    plays(state, card, true)
        .into_iter()
        .find(|action| {
            matches!(action, Action::PlayCard { play: CardPlay::Strong { mana: paid, .. }, .. } if *paid == mana)
        })
        .unwrap_or_else(|| panic!("{card:?} jouable avec {mana:?} : {:?}", legal(state)))
}

/// Le joueur dont c'est le tour reçoit un jeton de `token` et joue `card` renforcée avec.
#[track_caller]
pub fn strong_with(state: &GameState, card: CardId, token: ManaColor) -> (Vec<Event>, GameState) {
    let state = tokens(state, picker(state), &[token]);
    let action = strong_paid(&state, card, arcanum_core::ManaPayment::Token);
    let events = events_of(&state, &action);
    let state = after(&state, &events);
    (events, state)
}

/// `card` en main du joueur dont c'est le tour, un jeton de sa couleur et un noir.
pub fn armed(state: &GameState, card: Spell) -> GameState {
    let player = picker(state);
    let card = spell(card);
    let color = card.card().definition().expect("une carte").color;
    let state = tokens(state, player, &[ManaColor::Basic(color), BLACK]);
    apply(state, &Event::CardDrawn { player, card })
}

/// Les lancers de `card`, renforcés ou non, d'option `option`.
pub fn casts(state: &GameState, card: Spell, strong: bool, option: u8) -> Vec<Action> {
    plays(state, spell(card), strong)
        .into_iter()
        .filter(|action| {
            matches!(action, Action::PlayCard { play: CardPlay::Cast { option: o, .. }, .. } if *o == option)
        })
        .collect()
}

#[track_caller]
pub fn cast_action(state: &GameState, card: Spell, strong: bool, option: u8) -> Action {
    casts(state, card, strong, option)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("{card:?} se lance : {:?}", legal(state)))
}

/// `armed`, puis le premier lancer : ses événements et l'état.
#[track_caller]
pub fn cast(state: &GameState, card: Spell, strong: bool, option: u8) -> (Vec<Event>, GameState) {
    let state = armed(state, card);
    let events = events_of(&state, &cast_action(&state, card, strong, option));
    let state = after(&state, &events);
    (events, state)
}

/// L'option de Lecture d'esprit (et de Brûlure de mana) d'une couleur, dans l'ordre du contenu.
pub fn option_of(color: BasicColor) -> u8 {
    match color {
        BasicColor::Red => 0,
        BasicColor::Blue => 1,
        BasicColor::White => 2,
        BasicColor::Green => 3,
    }
}

// --- Unités ---

/// L'unité recrutée gratuitement par `player`, épuisée si `spent`.
pub fn recruited(state: &GameState, player: PlayerId, unit: UnitCard) -> GameState {
    let card = CommonCard::Unit(unit);
    let deck = card.deck();
    let mut order: Vec<CommonCard> = state.common_deck(deck).to_vec();
    order.retain(|other| *other != card);
    order.insert(0, card);
    after(
        state,
        &[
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
        ],
    )
}

pub fn unit(unit: Unit, copy: u8) -> UnitCard {
    UnitCard::new(unit, copy)
}

/// `unit` de `player` épuisée, comme par une activation.
pub fn spent(state: &GameState, player: PlayerId, unit: UnitCard) -> GameState {
    apply(
        state.clone(),
        &Event::UnitActivated {
            enemy: None,
            player,
            unit,
            ability: 0,
            option: 0,
            effect: arcanum_core::Effect::Nothing,
        },
    )
}

pub fn is_spent(state: &GameState, player: PlayerId, unit: UnitCard) -> bool {
    !state
        .units(player)
        .iter()
        .find(|owned| owned.card == unit)
        .expect("l'unité")
        .ready
}
