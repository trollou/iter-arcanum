//! Spec #228 : l'état posé des effets spéciaux entre joueurs, partagé par les tests d'arcanum-core
//! (`effets_speciaux_entre_joueurs`) et d'arcanum-ui (`effets_entre_joueurs`).

#![allow(dead_code)]

use super::*;
use arcanum_core::{Spell, TimeOfDay};

pub fn unit(unit: Unit) -> UnitCard {
    UnitCard::new(unit, 1)
}

pub fn spell(spell: Spell) -> CardId {
    CardId::new(DeedCard::Spell(spell), 1)
}

pub fn artifact(artifact: Artifact) -> CardId {
    CardId::new(DeedCard::Artifact(artifact), 1)
}

/// État posé : `card` dans la main de `player`.
pub fn drawn(state: &GameState, player: PlayerId, card: CardId) -> GameState {
    apply(state.clone(), &Event::CardDrawn { player, card })
}

pub fn black(state: &GameState, player: PlayerId) -> GameState {
    apply(
        state.clone(),
        &Event::ManaTokenGained {
            player,
            color: ManaColor::Black,
        },
    )
}

/// État posé : `count` unités de `player`, recrutées.
pub fn with_units(state: &GameState, player: PlayerId, units: &[UnitCard]) -> GameState {
    units.iter().fold(state.clone(), |state, &card| {
        recruited(&state, player, card)
    })
}

/// La carte et sa façon d'être jouée, pour une action de la main : (carte, renforcée, option).
pub fn card_play(action: &Action) -> Option<(CardId, bool, u8)> {
    match action {
        Action::PlayCard { card, play } => Some(match *play {
            CardPlay::Basic { option, .. } | CardPlay::Artifact { option, .. } => {
                (*card, false, option)
            }
            CardPlay::Strong { option, .. }
            | CardPlay::Boosted { option, .. }
            | CardPlay::ThrowAway { option, .. } => (*card, true, option),
            CardPlay::Cast { option, black, .. } => (*card, black.is_some(), option),
            CardPlay::Sideways(_) | CardPlay::SidewaysSkill { .. } => return None,
        }),
        _ => None,
    }
}

/// L'action légale qui joue `card` (renforcée ou non, option `option`) contre ces unités.
pub fn against(
    state: &GameState,
    card: CardId,
    strong: bool,
    option: u8,
    targets: &[UnitCard],
) -> Option<Action> {
    legal(state).into_iter().find(|candidate| match candidate {
        Action::OnDuelUnits { action, units } => {
            card_play(action) == Some((card, strong, option)) && units == targets
        }
        _ => false,
    })
}

/// L'action légale qui joue `card` sans unité visée.
pub fn plain(state: &GameState, card: CardId, strong: bool, option: u8) -> Option<Action> {
    legal(state)
        .into_iter()
        .find(|candidate| card_play(candidate) == Some((card, strong, option)))
}

/// Le joueur qui doit choisir active la capacité `ability` de son unité `unit`.
pub fn activate(state: &GameState, unit: UnitCard, ability: u8) -> GameState {
    let action = legal(state)
        .into_iter()
        .find(|action| {
            matches!(action, Action::ActivateUnit { unit: activated, ability: a, .. }
                if *activated == unit && *a == ability)
        })
        .unwrap_or_else(|| panic!("{unit:?}, capacité {ability}"));
    act(state, action)
}

/// B, défenseur complet, attaque le premier à distance avec Célérité renforcée (Attaque à distance
/// 3) et ces unités (capacité, mana rouge donné), puis valide ; A pare.
pub fn b_ranged_with(state: GameState, units: &[(UnitCard, u8)]) -> GameState {
    let state = token(&state, B, BasicColor::White);
    let (state, swiftness) = given(&state, B, arcanum_core::BasicAction::Swiftness);
    let mut state = played(&state, swiftness, true, 0);
    for &(unit, ability) in units {
        state = activate(&token(&state, B, BasicColor::Red), unit, ability);
    }
    let state = act(&state, Action::DeclareDuelAttack);
    assert_eq!(picker(&state), A);
    state
}

/// Une partie de nuit, A avant B (le mana noir sert de nuit, MKUE p. 4, 3.b).
pub fn night_start() -> GameState {
    let config = config(Scenario::blitz_conquest());
    let events = new_game(&config, &mut config.rngs());
    let new = events.iter().fold(GameState::default(), apply);
    let mut started = apply(
        new,
        &Event::RoundStarted {
            round: 2,
            time_of_day: TimeOfDay::Night,
        },
    );
    while pending_tactic(&started) {
        let player = picker(&started);
        let mut tactics = legal(&started)
            .into_iter()
            .filter(|action| matches!(action, Action::ChooseTactic { .. }));
        let chosen = if player == A {
            tactics.next()
        } else {
            tactics.next_back()
        };
        started = act(&started, chosen.expect("une tactique offerte"));
    }
    started
}

/// De nuit, A attaque B sur `hex` ; B choisit la défense complète.
pub fn night_duel_on(hex: arcanum_core::Hex) -> GameState {
    act(
        &attacked_on_from(keep_of_b_from(night_start()), hex),
        attend(true),
    )
}
