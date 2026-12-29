//! Spec #274 : assaut coopératif de cité dans les Conquêtes (MKUE p. 13, *Cooperative City
//! Assault*, 1 : *if players agree*). Tests à état posé, avec les aides de `cooperatif/mod.rs`
//! (spec #197).
//!
//! Joueurs : Léa (Arythea) la première dans l'ordre du tour (Lève-tôt), Sam (Tovak) le dernier
//! (Départ flamboyant), Max (Goldyx) entre eux à trois (Faux départ). Cité verte de niveau 3
//! (Conquête éclair), défenseurs Grey, Grey, Brown.

use arcanum_core::{
    Action, BasicAction, BasicColor, CardPlay, CityPoints, CooperativeAssaultOffer, Event,
    GameEndReason, GameState, Hex, ManaColor, ManaPayment, PlayerId, RivalSource, Scenario, Skill,
    SkillTarget, apply, final_score, legal_actions, view,
};

mod arene;
mod cooperatif;

use arene::CITY;
use cooperatif::*;

fn blitz(players: usize) -> GameState {
    conquest(
        Scenario::blitz_conquest().with_cooperative_assault(),
        players,
        3,
    )
}

// C1 — MKUE p. 13, 1.
#[test]
fn competitive_option_allows_cooperative_assault() {
    let state = blitz(2);
    assert_eq!(
        proposals(&state, LEA),
        vec![
            propose(&[(LEA, 1), (SAM, 2)]),
            propose(&[(LEA, 2), (SAM, 1)])
        ]
    );
    assert_eq!(
        view(&state, LEA).cooperative_assault_offers,
        [CooperativeAssaultOffer {
            city: CITY,
            color: BasicColor::Green,
            level: 3,
            defenders: 3,
            partners: vec![SAM],
            by_spell: false,
        }]
    );
}

// C2 — MKUE p. 13, 1 ; p. 19.
#[test]
fn full_conquest_option_allows_cooperative_assault() {
    let state = conquest(Scenario::full_conquest().with_cooperative_assault(), 2, 4);
    assert_eq!(proposals(&state, LEA).len(), 2);
    assert!(view(&state, LEA).cooperative_assault_offers.len() == 1);
}

// C3 — MKUE p. 13, 1 : sans l'option, comme avant.
#[test]
fn no_cooperative_assault_without_the_option() {
    let state = conquest(Scenario::blitz_conquest(), 2, 3);
    assert!(proposals(&state, LEA).is_empty());
    assert!(refused(&state, LEA, &propose(&[(LEA, 1), (SAM, 2)])));
    assert!(view(&state, LEA).cooperative_assault_offers.is_empty());
}

// C4 — spec #52 : la valeur par défaut d'une sauvegarde d'avant.
#[test]
fn cooperative_assault_option_defaults() {
    assert!(Scenario::full_cooperation().cooperative_assault_allowed());
    assert!(Scenario::blitz_cooperation().cooperative_assault_allowed());
    assert!(!Scenario::blitz_conquest().cooperative_assault_allowed());
    assert!(!Scenario::full_conquest().cooperative_assault_allowed());
    let with = Scenario::blitz_conquest().with_cooperative_assault();
    assert!(with.cooperative_assault_allowed());
    let saved = ron::to_string(&with).expect("sérialisé");
    assert!(saved.contains("cooperative_assault:true"));
    let old = saved.replace(",cooperative_assault:true", "");
    assert!(!old.contains("cooperative_assault"));
    let loaded: Scenario = ron::from_str(&old).expect("relu sans le champ");
    assert!(!loaded.cooperative_assault_allowed());
    assert_eq!(loaded, Scenario::blitz_conquest());
}

/// Léa propose (Léa 2, Sam 1), Sam accepte : la décision est à Léa.
fn accepted() -> GameState {
    let state = act(&blitz(2), propose(&[(LEA, 2), (SAM, 1)]));
    let state = act(&state, ACCEPT);
    assert_eq!(picker(&state), LEA);
    state
}

fn shields(state: &GameState, player: PlayerId) -> usize {
    state.city(CITY).map_or(0, |city| city.shields_of(player))
}

fn shield_events(events: &[Event], player: PlayerId) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, Event::CityShieldPlaced { player: p, .. } if *p == player))
        .count()
}

/// Les deux parts vaincues : les événements du combat de Sam, et l'état.
fn conquered() -> (Vec<Event>, GameState) {
    let (lea, state) = fight_all(&accepted());
    assert_eq!(picker(&state), SAM);
    let (sam, state) = fight_all(&state);
    let events = [lea, sam].concat();
    (events, state)
}

// C5 — MKUE p. 13, 3 à 7 ; p. 10 : chacun garde ses Boucliers et la Gloire de ses ennemis.
#[test]
fn competitive_assault_conquers_with_each_ones_shields() {
    let state = act(&blitz(2), propose(&[(LEA, 2), (SAM, 1)]));
    let events = events_of(&state, &ACCEPT);
    assert!(events.contains(&Event::RoundOrderTokenFlipped { player: SAM }));
    let (events, state) = conquered();
    assert_eq!(shield_events(&events, LEA), 2);
    assert_eq!(shield_events(&events, SAM), 1);
    assert!(events.contains(&Event::CityConquered {
        hex: CITY,
        leader: LEA,
    }));
    assert_eq!((shields(&state, LEA), shields(&state, SAM)), (2, 1));
}

// C6 — MKUE p. 13, 3.c : le refus rend la décision à l'initiateur, qui attaque seul.
#[test]
fn competitive_refusal_leaves_the_initiator_free() {
    let state = act(&blitz(2), propose(&[(LEA, 2), (SAM, 1)]));
    let state = act(&state, REFUSE);
    assert_eq!(picker(&state), LEA);
    assert!(!state.round_order_flipped(SAM));
    assert!(state.cooperative_assault().is_none());
    assert!(
        arcanum_core::legal_actions(&state, LEA)
            .iter()
            .any(|action| matches!(action, Action::MoveHero { to } if *to == CITY))
            || arcanum_core::legal_actions(&state, LEA)
                .iter()
                .any(|action| matches!(action, Action::PlayCard { .. }))
    );
}

// C7 — MKUE p. 12, 1.d ; spec #194 C32 : un héros au jeton retourné par l'assaut n'est pas
// attaquable ; son tour est passé ensuite.
#[test]
fn assault_flipped_hero_cannot_be_attacked() {
    let state = act(&blitz(3), propose(&[(LEA, 1), (SAM, 2)]));
    let state = act(&state, ACCEPT);
    let (_, state) = fight_all(&state);
    assert_eq!(picker(&state), SAM);
    let (events, state) = fight(&state, |_| false);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::CityConquered { .. }))
    );
    assert_eq!(state.figure(LEA), Some(arene::NEAR_CITY));
    assert_eq!(state.figure(SAM), Some(SAM_HEX));
    let (_, state) = end_turn_events(&state);
    let (_, state) = end_turn_events(&state);
    assert_eq!(picker(&state), MAX);
    assert!(state.round_order_flipped(SAM));
    let state = act(&move_points(&state, 3), Action::MoveHero { to: SAM_HEX });
    assert!(
        !arcanum_core::legal_actions(&state, MAX).contains(&Action::AttackPlayer { defender: SAM })
    );
    let (events, state) = end_turn_events(&state);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::ForcedWithdrawal { player, .. } if *player == MAX))
    );
    // Le tour de Sam est passé : son jeton se remet face visible.
    assert!(!state.round_order_flipped(SAM));
}

// C8 — MKUE p. 19, *Scoring* ; spec #193.
#[test]
fn cooperative_city_scores_leader_and_partner() {
    let (_, state) = conquered();
    let state = apply(
        state,
        &Event::GameEnded {
            reason: GameEndReason::LastRound,
        },
    );
    let points = |player| final_score(&state, player).cities;
    assert_eq!(
        points(LEA),
        Some(CityPoints {
            leader: 1,
            contributor: 0
        })
    );
    assert_eq!(
        points(SAM),
        Some(CityPoints {
            leader: 0,
            contributor: 1
        })
    );
    assert_eq!(points(LEA).map(|cities| cities.points()), Some(7));
    assert_eq!(points(SAM).map(|cities| cities.points()), Some(4));
}

// C9 — MKUE p. 19, *Special Rules* ; spec #193 : la Gloire de ligne de Sam seul, quand sa part
// vaincue lui fait franchir la ligne 8.
#[test]
fn blitz_line_fame_goes_to_the_participant() {
    let state = apply(
        accepted(),
        &Event::FameGained {
            player: SAM,
            fame: 6,
        },
    );
    assert_eq!(state.fame(SAM), 7);
    let (_, state) = fight_all(&state);
    assert_eq!(picker(&state), SAM);
    // Sam vainc sa part pour de bon : ses cartes jouées de côté en Attaque, puis la résolution.
    let state = act(&enter(&state), Action::StartCombat);
    let state = apply(
        state,
        &Event::CombatPhaseStarted {
            player: SAM,
            phase: arcanum_core::CombatPhase::Attack,
        },
    );
    let targets: Vec<_> = state
        .combat(SAM)
        .expect("combat")
        .enemies
        .iter()
        .map(|enemy| enemy.token)
        .collect();
    let mut state = act(&state, Action::DeclareAttack { targets });
    let cards: Vec<_> = state.hand(SAM).to_vec();
    for card in cards {
        state = act(
            &state,
            Action::PlayCard {
                card,
                play: arcanum_core::CardPlay::Sideways(arcanum_core::SidewaysEffect::Attack),
            },
        );
    }
    let events = events_of(&state, &Action::ResolveAttack);
    let line: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Event::LineFameGained { player, fame } => Some((*player, *fame)),
            _ => None,
        })
        .collect();
    assert_eq!(line, [(SAM, 1)]);
}

// C10 — MKUE p. 19, *Scenario End* ; Compendium, *Cities* S17 : la dernière cité.
#[test]
fn last_city_by_competitive_cooperative_assault() {
    let state = accepted();
    let cities = usize::from(state.scenario().expect("scénario").tile_deck().core_city);
    let others: Vec<Event> = (0..cities - 1)
        .flat_map(|i| {
            let hex = Hex::new(20 + i32::try_from(i).expect("petit"), 0);
            [
                Event::CityPlaced {
                    hex,
                    color: BasicColor::Green,
                    level: 3,
                },
                Event::CityConquered { hex, leader: LEA },
            ]
        })
        .collect();
    let state = others.iter().fold(state, apply);
    let (_, state) = fight_all(&state);
    let (events, mut state) = fight_all(&state);
    assert!(events.contains(&Event::LastTurnAnnounced { player: LEA }));
    let mut all = Vec::new();
    while state.game_end().is_none() {
        let (events, after) = end_turn_events(&state);
        all.extend(events);
        state = after;
    }
    let ended: Vec<PlayerId> = all
        .iter()
        .filter_map(|event| match event {
            Event::TurnEnded { player } => Some(*player),
            _ => None,
        })
        .collect();
    assert_eq!(ended, [LEA, SAM, LEA]);
    assert!(all.contains(&Event::RoundOrderTokenFlippedBack { player: SAM }));
}

// Spec #206, C47 — Compendium, *Skill Tokens* S6 : la part d'un invité compte pour son tour.
#[test]
fn cooperative_share_suffers_turn_effects() {
    let scenario = Scenario::blitz_conquest()
        .with_cooperative_assault()
        .with_interactions();
    let red = ManaColor::Basic(BasicColor::Red);
    let green = ManaColor::Basic(BasicColor::Green);
    let state = apply(
        conquest(scenario, 2, 3),
        &Event::SkillGained {
            player: LEA,
            skill: Skill::ManaExploit,
        },
    );
    let state = act(
        &state,
        Action::UseSkill {
            skill: Skill::ManaExploit,
            option: 0,
            unit: None,
            target: Some(SkillTarget::Color(red)),
        },
    );
    let state = act(&state, propose(&[(LEA, 2), (SAM, 1)]));
    let (_, state) = fight_all(&act(&state, ACCEPT));
    assert_eq!(picker(&state), SAM);
    let mana_draw = arene::card(BasicAction::ManaDraw, 1);
    let white = ManaColor::Basic(BasicColor::White);
    let state = [
        Event::CardDrawn {
            player: SAM,
            card: mana_draw,
        },
        Event::ManaTokenGained {
            player: SAM,
            color: white,
        },
    ]
    .iter()
    .fold(enter(&state), apply);
    let state = act(&state, Action::StartCombat);
    assert_eq!(state.payment_wounds(SAM, green), 1);
    let paid = legal_actions(&state, SAM)
        .into_iter()
        .find(|action| {
            matches!(
                action,
                Action::PlayCard {
                    card,
                    play: CardPlay::Strong {
                        mana: ManaPayment::Token,
                        ..
                    },
                } if *card == mana_draw
            )
        })
        .unwrap_or_else(|| panic!("Source de mana : {:?}", legal_actions(&state, SAM)));
    let events = events_of(&state, &paid);
    assert!(events.contains(&Event::WoundGiven {
        from: LEA,
        to: SAM,
        source: RivalSource::Skill(Skill::ManaExploit),
        payment: Some(white),
    }));
    let state = events.iter().fold(state, apply);
    assert_eq!(state.combat(SAM).expect("combat").wounds_to_hand, 1);
}

// L3 (spec #273) — Dans une Conquête, l'option ouvre aussi la proposition de loin.
#[test]
fn competitive_option_allows_a_remote_proposal() {
    let bent = |scenario: Scenario| {
        let state = placed(&conquest(scenario, 2, 3), LEA, REMOTE_VILLAGE);
        let state = holding(state, LEA, &[spell(arcanum_core::Spell::SpaceBending)]);
        let state = with_crystal(state, LEA, BasicColor::Blue);
        assert!(proposals(&state, LEA).is_empty());
        bend_space(&state)
    };
    let with = bent(Scenario::blitz_conquest().with_cooperative_assault());
    assert_eq!(proposals(&with, LEA).len(), 2);
    assert!(proposals(&bent(Scenario::blitz_conquest()), LEA).is_empty());
}
