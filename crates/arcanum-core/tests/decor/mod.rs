//! Décor des scénarios de la spec 056 et de la spec #6 (Effet maximum) : le bac à sable (Arythea),
//! la main, les dés, les offres ; et les aides qui les lisent.

#![allow(dead_code)]

use arcanum_core::{
    Action, BasicColor, CardId, CardPlay, DeedCard, EnemyToken, Event, GameState, Hex, InProgress,
    ManaColor, ManaPayment, Spell, TimeOfDay, apply, legal_actions,
};

use crate::arene::*;

/// Un décor de la spec 056 : le bac à sable (Arythea) de jour ou de nuit, la figurine, la main, les
/// dés de la Source, l'offre d'actions avancées et celle de sorts (dans l'ordre), puis des
/// événements de plus (cristaux…).
#[derive(Clone)]
pub struct Decor {
    pub time: TimeOfDay,
    pub figure: Hex,
    pub hand: Vec<CardId>,
    pub dice: Vec<ManaColor>,
    pub advanced: Vec<CardId>,
    pub spells: Vec<CardId>,
    pub placed: Vec<(EnemyToken, Hex)>,
    pub extra: Vec<Event>,
}

impl Default for Decor {
    fn default() -> Self {
        Self {
            time: TimeOfDay::Day,
            figure: PLAIN_W,
            hand: Vec::new(),
            dice: Sandbox::default().dice,
            advanced: Vec::new(),
            spells: Vec::new(),
            placed: Vec::new(),
            extra: Vec::new(),
        }
    }
}

impl Decor {
    pub fn events(&self) -> Vec<Event> {
        let mut events = Sandbox {
            time: self.time,
            figure: Some(self.figure),
            hand: self.hand.clone(),
            dice: self.dice.clone(),
            placed: self.placed.clone(),
            ..Sandbox::default()
        }
        .events();
        if !self.advanced.is_empty() {
            events.extend(advanced_offer(&self.advanced));
        }
        if !self.spells.is_empty() {
            events.extend(spell_offer(&self.spells));
        }
        events.extend(self.extra.iter().cloned());
        events
    }

    pub fn state(&self) -> GameState {
        self.events().iter().fold(GameState::default(), apply)
    }

    /// Le décor, avec les Rôdeurs sur les orques ②, puis le combat engagé contre eux (phase à
    /// distance).
    pub fn fighting(&self) -> GameState {
        let decor = Decor {
            placed: vec![(prowlers(), ORCS_2)],
            ..self.clone()
        };
        let state = done(&decor.state(), challenge(ORCS_2));
        done(&state, Action::StartCombat)
    }
}

pub fn spell(spell: Spell) -> CardId {
    CardId::new(DeedCard::Spell(spell), 1)
}

pub fn crystal(color: BasicColor) -> Event {
    Event::CrystalGained {
        player: SOLO,
        color,
    }
}

pub fn basic_color(color: BasicColor) -> ManaColor {
    ManaColor::Basic(color)
}

/// L'option `option` de l'effet de base de `card`, avec la carte à détruire ou défausser, la carte
/// prise dans une offre et le dé choisi.
pub fn basic_play(
    card: CardId,
    option: u8,
    discard: Option<CardId>,
    gain: Option<CardId>,
    die: Option<u8>,
) -> Action {
    Action::PlayCard {
        card,
        play: CardPlay::Basic {
            option,
            discard,
            mana: None,
            with: None,
            gain,
            die,
        },
    }
}

/// L'option `option` de l'effet renforcé de `card` payé par `mana`, avec la carte à détruire, la
/// carte prise dans une offre et le mana en plus.
pub fn strong_play(
    card: CardId,
    option: u8,
    mana: ManaPayment,
    discard: Option<CardId>,
    gain: Option<CardId>,
    extra_mana: Option<ManaPayment>,
) -> Action {
    Action::PlayCard {
        card,
        play: CardPlay::Strong {
            option,
            discard,
            mana,
            set_dice: [None, None],
            with: None,
            extra_mana,
            gain,
        },
    }
}

/// Les `PlayCard` légaux de `card` joués pour un effet (ni de côté).
pub fn effect_plays(state: &GameState, card: CardId) -> Vec<CardPlay> {
    legal_actions(state, SOLO)
        .into_iter()
        .filter_map(|action| match action {
            Action::PlayCard { card: played, play } if played == card => Some(play),
            _ => None,
        })
        .filter(|play| !matches!(play, CardPlay::Sideways(_)))
        .collect()
}

pub fn end_turn() -> Action {
    Action::EndTurn {
        discard: Vec::new(),
        reclaim: None,
        glade: None,
        steady_tempo: false,
    }
}

/// La carte est-elle encore quelque part chez le joueur : main, défausse, deck, zone de jeu ?
pub fn owned_anywhere(state: &GameState, card: CardId) -> bool {
    state.hand(SOLO).contains(&card)
        || state.discard_pile(SOLO).contains(&card)
        || state.deck(SOLO).contains(&card)
        || state
            .play_area(SOLO)
            .iter()
            .any(|played| played.card == card)
}

pub fn dice(colors: &[ManaColor]) -> Vec<ManaColor> {
    colors.to_vec()
}

pub const GREEN: ManaColor = ManaColor::Basic(BasicColor::Green);
pub const BLUE: ManaColor = ManaColor::Basic(BasicColor::Blue);
pub const WHITE: ManaColor = ManaColor::Basic(BasicColor::White);
pub const RED: ManaColor = ManaColor::Basic(BasicColor::Red);

pub fn wounds_in_hand(state: &GameState) -> usize {
    state
        .hand(SOLO)
        .iter()
        .filter(|card| card.card().is_wound())
        .count()
}

/// Les points de l'attaque ou de la parade en cours.
pub fn in_progress_points(state: &GameState) -> arcanum_core::ElementPoints {
    match state
        .combat(SOLO)
        .and_then(|combat| combat.in_progress.clone())
    {
        Some(
            InProgress::Attack { points, .. }
            | InProgress::Block { points, .. }
            | InProgress::DuelBlock { points, .. },
        ) => points,
        None => panic!("aucune attaque ni parade en cours"),
    }
}

/// Le combat contre les Rôdeurs, en phase d'attaque, l'attaque contre eux déclarée.
pub fn attacking(hand: Vec<CardId>) -> GameState {
    let state = Decor {
        hand,
        ..Decor::default()
    }
    .fighting();
    let state = skip_to_attack_phase(&state);
    done(&state, declare(&[prowlers()]))
}
