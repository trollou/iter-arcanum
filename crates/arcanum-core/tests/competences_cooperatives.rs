//! Scénarios de la spec #267 : compétences coopératives rendues par un allié. Tests à état posé,
//! comme `cooperation.rs` : la compétence ajoutée devant son propriétaire par événement (comme
//! `owning` de `competences_second_lot.rs`), le hasard ne tirant pas une compétence précise.
//!
//! Joueurs : Léa (Arythea), Max (Goldyx), Sam (Tovak) ; à 3, l'ordre du tour est Léa, Max, le
//! fantôme, Sam (`three_at_lea`).

use arcanum_core::{
    Action, BasicAction, BasicColor, CardPlay, CenterSkillView, Event, GameState, ManaColor,
    ModifierKind, ModifierSource, PlayerId, Scenario, SidewaysEffect, Skill, SkillState,
    SkillTarget, TerrainChange, apply, legal_actions, view,
};

mod arene;
mod cooperatif;

use arene::{card, wound};
use cooperatif::*;

// --- Aides ---

fn owning(state: GameState, player: PlayerId, skill: Skill) -> GameState {
    apply(state, &Event::SkillGained { player, skill })
}

fn centered(
    state: GameState,
    player: PlayerId,
    skill: Skill,
    color: Option<ManaColor>,
) -> GameState {
    let state = owning(state, player, skill);
    apply(
        state,
        &Event::SkillPlacedInCenter {
            player,
            skill,
            color,
        },
    )
}

fn skill_state(state: &GameState, player: PlayerId, skill: Skill) -> Option<SkillState> {
    state
        .skills(player)
        .iter()
        .find(|owned| owned.skill == skill)
        .map(|owned| owned.state)
}

fn with_wound(state: GameState, player: PlayerId, copy: u16) -> GameState {
    apply(
        state,
        &Event::DuelWoundsTaken {
            player,
            wounds: vec![wound(copy)],
        },
    )
}

/// Les Blessures jouables de côté avec le Rituel de guérison, en Mouvement.
fn ritual_plays(state: &GameState, player: PlayerId) -> Vec<Action> {
    legal_actions(state, player)
        .into_iter()
        .filter(|action| {
            matches!(
                action,
                Action::PlayCard {
                    play: CardPlay::SidewaysSkill {
                        skill: Skill::RitualOfPain,
                        sideways: SidewaysEffect::Move,
                        ..
                    },
                    ..
                }
            )
        })
        .collect()
}

fn skill_uses(state: &GameState, player: PlayerId, skill: Skill) -> Vec<Action> {
    legal_actions(state, player)
        .into_iter()
        .filter(|action| matches!(action, Action::UseSkill { skill: used, .. } if *used == skill))
        .collect()
}

/// Les tours finissent un à un jusqu'à celui de `player` (après au moins une fin de tour).
fn until(state: &GameState, player: PlayerId) -> GameState {
    let mut state = end_turn(state);
    for _ in 0..8 {
        if picker(&state) == player {
            return state;
        }
        state = end_turn(&state);
    }
    panic!("le tour de {player:?} n'arrive pas");
}

/// Le joueur déclare sa première attaque ou parade possible.
fn declared(state: &GameState, player: PlayerId) -> GameState {
    let declare = legal_actions(state, player)
        .into_iter()
        .find(|action| {
            matches!(
                action,
                Action::DeclareAttack { .. } | Action::DeclareBlock { .. }
            )
        })
        .expect("une déclaration");
    act(state, declare)
}

fn green() -> ManaColor {
    ManaColor::Basic(BasicColor::Green)
}

fn red() -> ManaColor {
    ManaColor::Basic(BasicColor::Red)
}

// --- Contenu ---

// C1 — MKUE p. 3 ; Compendium, *Skill Tokens* S5 : la coopérative reste dans chaque pile.
#[test]
fn cooperative_skill_piles_keep_cooperative_skill() {
    let state = start(Scenario::full_cooperation(), 3);
    for player in [LEA, SAM, MAX] {
        let pile = state.skill_pile(player);
        assert_eq!(pile.len(), 10, "{player:?}");
        assert!(
            pile.iter().any(|skill| skill.definition().cooperative),
            "{player:?}"
        );
    }
    assert!(state.dummy().expect("un fantôme").skills().is_empty());
}

// --- Rendre la compétence ---

// C3 — texte du Rituel de guérison ; Compendium, *Ritual of Pain* S1.
#[test]
fn ally_returns_ritual_of_pain() {
    let state = owning(three_at_lea(), LEA, Skill::RitualOfPain);
    let place = skill_uses(&state, LEA, Skill::RitualOfPain)
        .into_iter()
        .next()
        .expect("le Rituel se pose");
    let state = act(&state, place);
    assert_eq!(
        skill_state(&state, LEA, Skill::RitualOfPain),
        Some(SkillState::InCenter)
    );
    // Léa n'en tire rien pour elle-même.
    let state = with_wound(state, LEA, 5);
    assert!(ritual_plays(&state, LEA).is_empty());
    let state = until(&state, SAM);
    let state = with_wound(with_wound(state, SAM, 1), SAM, 2);
    let plays = ritual_plays(&state, SAM);
    assert!(!plays.is_empty());
    let events = events_of(&state, &plays[0]);
    assert!(events.contains(&Event::CenterAdvantageUsed {
        player: SAM,
        skill: Skill::RitualOfPain,
    }));
    assert!(events.contains(&Event::CenterSkillReturned {
        player: LEA,
        skill: Skill::RitualOfPain,
    }));
    let state = events.iter().fold(state, apply);
    assert_eq!(state.move_points(SAM), 3);
    assert_eq!(
        skill_state(&state, LEA, Skill::RitualOfPain),
        Some(SkillState::Flipped)
    );
    // Une seconde Blessure de côté : refusée.
    assert!(ritual_plays(&state, SAM).is_empty());
}

// C4 — *Ritual of Pain* S1 : en combat aussi, la Blessure de côté donne Parade 3.
#[test]
fn ally_ritual_in_combat() {
    let state = centered(accepted_two(), SAM, Skill::RitualOfPain, None);
    let state = act(
        &act(&enter(&state), Action::StartCombat),
        Action::NextCombatPhase,
    );
    let state = declared(&with_wound(state, LEA, 5), LEA);
    let blocks: Vec<Action> = legal_actions(&state, LEA)
        .into_iter()
        .filter(|action| {
            matches!(
                action,
                Action::PlayCard {
                    play: CardPlay::SidewaysSkill {
                        skill: Skill::RitualOfPain,
                        sideways: SidewaysEffect::Block,
                        ..
                    },
                    ..
                }
            )
        })
        .collect();
    assert!(!blocks.is_empty(), "{:?}", legal_actions(&state, LEA));
    let events = events_of(&state, &blocks[0]);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::CardPlayed { effect, .. }
        if format!("{effect:?}").contains("Block") && format!("{effect:?}").contains('3')))
    );
}

// C5 — Compendium, *SOURCE Opening* S1 à S5.
#[test]
fn ally_returns_source_opening() {
    let state = centered(end_turn(&three_at_lea()), MAX, Skill::SourceOpening, None);
    let state = until(&state, SAM);
    let state = apply(
        apply(
            state,
            &Event::DieRerolled {
                die: 0,
                color: green(),
            },
        ),
        &Event::DieRerolled {
            die: 1,
            color: ManaColor::Gold,
        },
    );
    let take_green = Action::UseSkill {
        skill: Skill::SourceOpening,
        option: 0,
        unit: None,
        target: Some(SkillTarget::Die(0)),
    };
    let take_gold = Action::UseSkill {
        skill: Skill::SourceOpening,
        option: 0,
        unit: None,
        target: Some(SkillTarget::Die(1)),
    };
    let uses = skill_uses(&state, SAM, Skill::SourceOpening);
    assert!(uses.contains(&take_green), "{uses:?}");
    assert!(!uses.contains(&take_gold));
    let max_green = state.inventory(MAX).crystals(BasicColor::Green);
    let events = events_of(&state, &take_green);
    assert!(events.contains(&Event::CenterSkillReturned {
        player: MAX,
        skill: Skill::SourceOpening,
    }));
    let state = events.iter().fold(state, apply);
    assert!(state.mana_tokens(SAM).contains(&green()));
    assert_eq!(
        state.inventory(MAX).crystals(BasicColor::Green),
        max_green + 1
    );
    assert_eq!(
        skill_state(&state, MAX, Skill::SourceOpening),
        Some(SkillState::Flipped)
    );
    // À la fin de son tour, Sam garde ce dé tel quel, ou le relance.
    assert!(legal_actions(&state, SAM).contains(&Action::KeepSourceDie));
}

// D3 — le propriétaire à 3 cristaux de la couleur ne reçoit rien ; l'allié a son dé.
#[test]
fn full_owner_gets_no_crystal_from_source_opening() {
    let mut state = centered(end_turn(&three_at_lea()), MAX, Skill::SourceOpening, None);
    for _ in 0..3 {
        state = apply(
            state,
            &Event::CrystalGained {
                player: MAX,
                color: BasicColor::Green,
            },
        );
    }
    let state = until(&state, SAM);
    let state = apply(
        state,
        &Event::DieRerolled {
            die: 0,
            color: green(),
        },
    );
    let take = Action::UseSkill {
        skill: Skill::SourceOpening,
        option: 0,
        unit: None,
        target: Some(SkillTarget::Die(0)),
    };
    let events = events_of(&state, &take);
    assert!(!events.iter().any(|event| matches!(
        event,
        Event::CrystalGained { player, .. } if *player == MAX
    )));
    let state = events.iter().fold(state, apply);
    assert!(state.mana_tokens(SAM).contains(&green()));
}

/// Léa attaque dans l'assaut, un Rage dans la main et un dé rouge ; renvoie l'état et l'action de
/// jouer Rage renforcée payée par le dé rouge.
fn lea_with_rage_in_attack(owner: PlayerId) -> (GameState, Action) {
    let state = centered(accepted_two(), owner, Skill::ManaOverload, Some(red()));
    let state = apply(
        state,
        &Event::DieRerolled {
            die: 0,
            color: red(),
        },
    );
    let state = act(&enter(&state), Action::StartCombat);
    let state = apply(
        state,
        &Event::CombatPhaseStarted {
            player: LEA,
            phase: arcanum_core::CombatPhase::Attack,
        },
    );
    let rage = card(BasicAction::Rage, 9);
    let state = apply(
        state,
        &Event::DuelWoundsTaken {
            player: LEA,
            wounds: vec![rage],
        },
    );
    (declared(&state, LEA), arene::strong(rage, 0))
}

fn played_effect(events: &[Event]) -> String {
    events
        .iter()
        .find_map(|event| match event {
            Event::CardPlayed { effect, .. } => Some(format!("{effect:?}")),
            _ => None,
        })
        .expect("une carte jouée")
}

// C6 — texte de Surcharge de mana ; Compendium, *Mana Overload* S6.
#[test]
fn ally_triggers_mana_overload() {
    let (state, strong) = lea_with_rage_in_attack(SAM);
    let events = events_of(&state, &strong);
    assert!(played_effect(&events).contains('8'), "{events:?}");
    assert!(events.contains(&Event::CenterSkillReturned {
        player: SAM,
        skill: Skill::ManaOverload,
    }));
    let state = events.iter().fold(state, apply);
    assert_eq!(
        skill_state(&state, SAM, Skill::ManaOverload),
        Some(SkillState::Flipped)
    );
}

// C7 — Compendium, *Skill Tokens* S5 : jamais pour le propriétaire.
#[test]
fn owner_never_gets_mana_overload() {
    let (state, strong) = lea_with_rage_in_attack(LEA);
    let events = events_of(&state, &strong);
    assert!(played_effect(&events).contains('4'), "{events:?}");
    let state = events.iter().fold(state, apply);
    assert_eq!(
        skill_state(&state, LEA, Skill::ManaOverload),
        Some(SkillState::InCenter)
    );
}

fn calm_reduction(state: &GameState, player: PlayerId) -> Option<u8> {
    state
        .modifiers(player)
        .iter()
        .filter(|modifier| modifier.source == ModifierSource::Skill(Skill::CalmingTheWeather))
        .find_map(|modifier| match modifier.kind {
            ModifierKind::TerrainCost {
                change: TerrainChange::Reduce { by, .. },
                ..
            } => Some(by),
            _ => None,
        })
}

// C8 — texte de Temps calme ; D2 : l'allié le rend au choix.
#[test]
fn ally_gets_calming_the_weather() {
    let state = owning(three_at_lea(), LEA, Skill::CalmingTheWeather);
    let place = skill_uses(&state, LEA, Skill::CalmingTheWeather)
        .into_iter()
        .next()
        .expect("Temps calme se pose");
    let state = act(&state, place);
    assert_eq!(calm_reduction(&state, LEA), Some(2));
    // Max ne le rend pas : rien ne change pour lui.
    let state = end_turn(&state);
    assert_eq!(picker(&state), MAX);
    assert_eq!(calm_reduction(&state, MAX), None);
    assert!(!skill_uses(&state, MAX, Skill::CalmingTheWeather).is_empty());
    let state = until(&state, SAM);
    assert_eq!(calm_reduction(&state, SAM), None);
    let uses = skill_uses(&state, SAM, Skill::CalmingTheWeather);
    assert!(!uses.is_empty());
    let state = act(&state, uses[0].clone());
    assert_eq!(calm_reduction(&state, SAM), Some(1));
    assert_eq!(
        skill_state(&state, LEA, Skill::CalmingTheWeather),
        Some(SkillState::Flipped)
    );
}

// Issue #533 — MKUE p. 6, 3 : la compétence d'un allié rendue, le tour est commencé : plus d'annonce.
#[test]
fn returning_an_allys_skill_begins_the_turn() {
    let state = centered(
        end_turn(&three_at_lea()),
        LEA,
        Skill::CalmingTheWeather,
        None,
    );
    assert_eq!(picker(&state), MAX);
    // Sa figurine est posée là depuis son tour d'avant.
    let state = apply(state, &Event::TurnEnded { player: MAX });
    let state = state
        .deck(MAX)
        .to_vec()
        .into_iter()
        .fold(state, |state, card| {
            apply(state, &Event::CardDrawn { player: MAX, card })
        });
    let announces =
        |state: &GameState| legal_actions(state, MAX).contains(&Action::AnnounceEndOfRound);
    assert!(announces(&state));
    let uses = skill_uses(&state, MAX, Skill::CalmingTheWeather);
    assert!(!announces(&act(&state, uses[0].clone())));
}

// C9 — MKUE p. 5, 4.b ; Compendium, *Skill Tokens* S5 : au tour suivant du propriétaire, plus rien.
#[test]
fn owner_takes_skill_back_without_advantage() {
    let state = centered(three_at_lea(), LEA, Skill::RitualOfPain, None);
    let state = centered(state, MAX, Skill::SourceOpening, None);
    let state = until(&state, LEA);
    assert_eq!(
        skill_state(&state, LEA, Skill::RitualOfPain),
        Some(SkillState::Flipped)
    );
    assert!(state.center_advantages(LEA).is_empty());
    let state = with_wound(state, LEA, 5);
    assert!(ritual_plays(&state, LEA).is_empty());
    assert!(skill_uses(&state, LEA, Skill::SourceOpening).is_empty());
}

// C10 — MKUE p. 5, 4.b : Max ne la rend pas, Sam le peut encore ; sinon, reprise au tour de Léa.
#[test]
fn second_ally_may_return_skill() {
    let state = centered(three_at_lea(), LEA, Skill::RitualOfPain, None);
    let state = until(&state, SAM);
    let state = with_wound(state, SAM, 1);
    assert!(!ritual_plays(&state, SAM).is_empty());
    let (events, state) = end_turn_events(&state);
    let returned = events
        .iter()
        .position(|event| {
            *event
                == Event::CenterSkillReturned {
                    player: LEA,
                    skill: Skill::RitualOfPain,
                }
        })
        .expect("reprise au tour de Léa");
    let started = events
        .iter()
        .position(|event| matches!(event, Event::TurnStarted { player, .. } if *player == LEA))
        .expect("le tour de Léa");
    assert!(returned < started);
    assert_eq!(picker(&state), LEA);
}

// C11 — MKUE p. 6, 2.c ; Compendium, *Skill Tokens* S4 : le tour passé reprend la compétence.
#[test]
fn skipped_turn_takes_skill_back() {
    let state = centered(two(), SAM, Skill::RitualOfPain, None);
    let state = act(&state, propose(&[(LEA, 2), (SAM, 1)]));
    let state = act(&state, ACCEPT);
    let (_, state) = fight_all(&state);
    let (_, mut state) = fight_all(&state);
    let mut all = Vec::new();
    for _ in 0..4 {
        let (events, after) = end_turn_events(&state);
        all.extend(events);
        state = after;
        if all.contains(&Event::RoundOrderTokenFlippedBack { player: SAM }) {
            break;
        }
    }
    let returned = all
        .iter()
        .position(|event| {
            *event
                == Event::CenterSkillReturned {
                    player: SAM,
                    skill: Skill::RitualOfPain,
                }
        })
        .unwrap_or_else(|| panic!("reprise : {all:?}"));
    let flipped = all
        .iter()
        .position(|event| *event == Event::RoundOrderTokenFlippedBack { player: SAM })
        .expect("jeton d'ordre retourné");
    assert!(returned < flipped);
    assert_eq!(
        skill_state(&state, SAM, Skill::RitualOfPain),
        Some(SkillState::Flipped)
    );
}

// C12 — Compendium, *Skill Tokens* S6 : l'invité rend la compétence dans sa part de l'assaut.
#[test]
fn guest_returns_skill_in_cooperative_assault() {
    let state = centered(two(), LEA, Skill::RitualOfPain, None);
    let state = act(&state, propose(&[(LEA, 2), (SAM, 1)]));
    let state = act(&state, ACCEPT);
    let (_, state) = fight_all(&state);
    assert_eq!(picker(&state), SAM);
    let state = act(
        &act(&enter(&state), Action::StartCombat),
        Action::NextCombatPhase,
    );
    let state = declared(&with_wound(state, SAM, 5), SAM);
    let blocks = legal_actions(&state, SAM)
        .into_iter()
        .filter(|action| {
            matches!(
                action,
                Action::PlayCard {
                    play: CardPlay::SidewaysSkill {
                        skill: Skill::RitualOfPain,
                        ..
                    },
                    ..
                }
            )
        })
        .count();
    assert!(blocks > 0, "{:?}", legal_actions(&state, SAM));
}

// C13 — Compendium, *Time Bending* S14 : un tour en plus n'est pas le tour suivant.
#[test]
fn time_bending_keeps_cooperative_skill() {
    let state = centered(two(), LEA, Skill::RitualOfPain, None);
    let state = apply(
        state,
        &Event::CardsReturnedToHand {
            player: LEA,
            cards: Vec::new(),
        },
    );
    let (events, state) = end_turn_events(&state);
    assert!(events.contains(&Event::ExtraTurnStarted { player: LEA }));
    assert_eq!(picker(&state), LEA);
    assert_eq!(
        skill_state(&state, LEA, Skill::RitualOfPain),
        Some(SkillState::InCenter)
    );
    assert!(!state.center_advantages(LEA).is_empty());
    let (_, state) = end_turn_events(&state);
    assert_eq!(picker(&state), SAM);
    let state = with_wound(state, SAM, 1);
    assert!(!ritual_plays(&state, SAM).is_empty());
}

// --- Vue ---

// C15 — la vue liste les compétences au centre de tous, et si ce joueur peut les rendre.
#[test]
fn view_lists_center_skills() {
    let state = centered(three_at_lea(), LEA, Skill::RitualOfPain, None);
    let state = end_turn(&state);
    assert_eq!(picker(&state), MAX);
    let entry = |can_return| CenterSkillView {
        owner: LEA,
        skill: Skill::RitualOfPain,
        color: None,
        can_return,
    };
    assert_eq!(view(&state, MAX).center_skills, vec![entry(true)]);
    assert_eq!(view(&state, LEA).center_skills, vec![entry(false)]);
    assert_eq!(view(&state, SAM).center_skills, vec![entry(false)]);
}
