//! Spec #206 : les ordinateurs face aux compétences et sorts contre les autres joueurs (C49 à C56),
//! et l'option des interactions dans l'arène.

use arcanum_core::{
    Action, AdvancedAction, AiLevel, BasicAction, BasicColor, CardId, CardPlay, Event,
    FrontierReason, GameConfig, GameRngs, GameRunner, GameState, Hero, Hex, ManaPayment, Player,
    PlayerId, RngUsage, Scenario, ScenarioId, SimStep, Simulator, Skill, SkillState, SkillTarget,
    Spell, Unit, legal_actions, view,
};
use arcanum_players::arena::args::{Command, parse};
use arcanum_players::arena::{ArenaConfig, SeatSpec, game_config, replay_command};
use arcanum_players::heuristic::{AiParams, HeuristicPlayer, frontier_value, note, turn_end_note};
use rand::RngExt;

// Décor partagé avec les tests d'arcanum-core : Conquête éclair avec interactions.
#[path = "../../arcanum-core/tests/rivaux/mod.rs"]
mod rivaux;
use rivaux::*;

fn normal() -> AiParams {
    AiParams::embedded(AiLevel::Normal).expect("paramètres de Normal")
}

/// L'action que joue l'ordinateur à qui revient la décision, avec ces paramètres.
fn decided_with(state: &GameState, params: &AiParams) -> Action {
    let player = picker(state);
    let actions = legal_actions(state, player);
    let mut computer = HeuristicPlayer::new(1, params.clone());
    let simulator = Simulator::new(state).expect("une décision attend");
    computer.request_with_simulator(&view(state, player), &actions, simulator);
    actions[computer.poll().expect("une réponse")].clone()
}

fn decided(state: &GameState) -> Action {
    decided_with(state, &normal())
}

/// Les actions et les événements du tour de l'ordinateur qui doit choisir, jusqu'à la fin de son tour.
fn turn_of(state: &GameState) -> (Vec<Action>, Vec<Event>, GameState) {
    let player = picker(state);
    let mut state = state.clone();
    let (mut actions, mut events) = (Vec::new(), Vec::new());
    for _ in 0..60 {
        let action = decided(&state);
        let step = events_of(&state, &action);
        state = after(&state, &step);
        actions.push(action);
        let ended = step
            .iter()
            .any(|event| matches!(event, Event::TurnEnded { player: p } if *p == player));
        events.extend(step);
        if ended {
            return (actions, events, state);
        }
    }
    panic!("le tour de {player:?} ne finit pas : {actions:?}");
}

/// Lecture d'esprit bleue de A, lancée ; `steal` : Vol d'esprit.
fn mind(state: &GameState, steal: bool) -> GameState {
    cast(state, Spell::MindRead, steal, option_of(BasicColor::Blue)).1
}

fn stamina() -> CardId {
    basic(BasicAction::Stamina, 1)
}

fn determination() -> CardId {
    basic(BasicAction::Determination, 1)
}

// C49 — Spec #206, D2 : l'action de base plutôt que l'action avancée, où qu'elle soit dans la main.
#[test]
fn ai_discards_its_least_valuable_match() {
    // Deux actions avancées bleues autour de l'action de base.
    let hand = [
        advanced(AdvancedAction::IceBolt),
        stamina(),
        advanced(AdvancedAction::FrostBridge),
    ];
    let state = mind(&with_hand(&day(2), B, &hand), false);
    assert_eq!(picker(&state), B);
    assert_eq!(decided(&state), Action::DiscardForRival { card: stamina() });
}

// C50 — Carte Mind Steal : la meilleure action défaussée ; une action de base n'est pas prise.
#[test]
fn ai_steals_only_a_better_card() {
    let bolt = advanced(AdvancedAction::IceBolt);
    let both = with_hand(&with_hand(&night(3), B, &[stamina()]), C, &[bolt]);
    let state = mind(&both, true);
    assert_eq!(picker(&state), A);
    assert_eq!(
        decided(&state),
        Action::StealCard {
            from: C,
            card: bolt
        }
    );
    let state = mind(&with_hand(&night(2), B, &[stamina()]), true);
    assert_eq!(picker(&state), A);
    assert_eq!(decided(&state), Action::DeclineInteraction);
}

// C51 — Carte Energy Flow : chez chaque adversaire, l'unité du plus haut niveau permis.
#[test]
fn ai_spends_the_best_unit() {
    let peasants = |copy| unit(Unit::Peasants, copy);
    let guards = unit(Unit::UtemGuardsmen, 1);
    let state = spent(&recruited(&day(3), A, peasants(1)), A, peasants(1));
    let state = recruited(&recruited(&state, B, peasants(2)), B, guards);
    let state = recruited(&state, C, peasants(3));
    let state = cast(&state, Spell::EnergyFlow, false, 0).1;
    assert_eq!(picker(&state), A);
    let first = decided(&state);
    assert_eq!(
        first,
        Action::SpendRivalUnit {
            owner: B,
            unit: guards
        }
    );
    assert_eq!(
        decided(&act(&state, first)),
        Action::SpendRivalUnit {
            owner: C,
            unit: peasants(3)
        }
    );
}

// C52 — Carte Mana Meltdown ; MKUE p. 5, « Using mana » 1.b : au plus trois cristaux d'une couleur.
#[test]
fn ai_takes_a_lost_crystal() {
    let robbed = |held: &[BasicColor]| {
        let state = crystals(&crystals(&day(2), A, held), B, &[BasicColor::Red]);
        // Payé par le jeton : un cristal rouge dépensé ferait de la place.
        let state = armed(&state, Spell::ManaMeltdown);
        let paid = casts(&state, Spell::ManaMeltdown, false, 0)
            .into_iter()
            .find(|action| {
                matches!(
                    action,
                    Action::PlayCard {
                        play: CardPlay::Cast {
                            mana: ManaPayment::Token,
                            ..
                        },
                        ..
                    }
                )
            })
            .expect("payable par le jeton");
        let state = act(&state, paid);
        assert_eq!(picker(&state), A);
        decided(&state)
    };
    let red = BasicColor::Red;
    assert_eq!(robbed(&[red, red]), Action::TakeLostCrystal { color: red });
    assert_eq!(robbed(&[red, red, red]), Action::DeclineInteraction);
}

/// A a une Blessure et le Rituel de souffrance, B est à deux cases.
fn ritual_state() -> GameState {
    let state = placed(&day(2), A, Hex::new(0, 0));
    let state = placed(&state, B, Hex::new(2, 0));
    let state = with_hand(&state, A, &[wound(1), stamina()]);
    owning(&state, A, Skill::HealingRitual)
}

// C53 — Compendium, *Healing Ritual* : la Blessure au héros plutôt qu'à la pile, par le terme
// `setbacks`.
#[test]
fn ai_values_opponent_setbacks() {
    let state = ritual_state();
    let (actions, _, _) = turn_of(&state);
    let used: Vec<&Action> = actions
        .iter()
        .filter(|action| matches!(action, Action::UseSkill { .. }))
        .collect();
    assert!(
        matches!(
            used[..],
            [Action::UseSkill {
                skill: Skill::HealingRitual,
                target: Some(SkillTarget::Player(B)),
                ..
            }]
        ),
        "{used:?}"
    );
    // Le terme compte une fois chaque Blessure, chaque cristal et chaque unité.
    let params = normal();
    let weight = |state: &GameState| {
        let mut none = params.clone();
        none.note.setbacks = 0.0;
        let seen = view(state, A);
        turn_end_note(&seen, &params) - turn_end_note(&seen, &none)
    };
    assert_eq!(weight(&state), 0.0);
    let given = after(
        &state,
        &[
            Event::WoundGiven {
                from: A,
                to: B,
                source: arcanum_core::RivalSource::Skill(Skill::HealingRitual),
                payment: None,
            },
            Event::CrystalLost {
                by: A,
                spell: spell(Spell::ManaMeltdown),
                player: B,
                color: BasicColor::Red,
            },
            Event::UnitSpentByOther {
                by: A,
                spell: spell(Spell::EnergyFlow),
                owner: B,
                unit: unit(Unit::Peasants, 1),
            },
        ],
    );
    assert!((weight(&given) - 3.0 * params.note.setbacks).abs() < 1e-9);
}

// C54 — Cristallisation se paie en rouge ou en bleu pour un cristal : la couleur que Mana imposé ne punit
// pas.
#[test]
fn ai_avoids_a_punished_mana() {
    for spared in [BasicColor::Red, BasicColor::Blue] {
        let state = until(
            &exploiting(&day(2), arcanum_core::ManaColor::Basic(spared)),
            B,
        );
        let state = with_hand(&state, B, &[basic(BasicAction::Crystallize, 1)]);
        let state = tokens(&state, B, &[RED, BLUE]);
        let (_, events, _) = turn_of(&state);
        assert!(given_wounds(&events).is_empty(), "{spared:?} : {events:?}");
        let paid = Event::ManaTokenUsed {
            player: B,
            color: arcanum_core::ManaColor::Basic(spared),
        };
        assert!(events.contains(&paid), "{spared:?} : {events:?}");
    }
}

// C55 — Compendium, *Source Freeze* S3 : son tour suivant finit, le cristal pris.
#[test]
fn ai_takes_the_frozen_crystal() {
    let state = using(&day(2), Skill::SourceFreeze, None);
    let state = source(&until(&state, A), &[BLUE, GOLD, BLACK, GOLD, GOLD]);
    let (actions, _, after) = turn_of(&state);
    assert!(actions.contains(&Action::TakeFrozenCrystal {
        color: BasicColor::Blue
    }));
    assert_eq!(picker(&after), B);
}

// A5 — Source gelée au centre vaut le cristal que son propriétaire prendra au tour suivant : sans cela,
// l'ordinateur ne la posait jamais.
#[test]
fn ai_puts_the_freeze_for_a_crystal_to_come() {
    let state = owning(&day(2), A, Skill::SourceFreeze);
    let (actions, _, after) = turn_of(&state);
    assert_eq!(
        skill_state(&after, A, Skill::SourceFreeze),
        Some(SkillState::InCenter),
        "{actions:?}"
    );
}

/// La valeur que Normal donne à `action`, qui atteint une frontière, et ses raisons.
fn frontier_worth(state: &GameState, action: &Action) -> (f64, Vec<FrontierReason>) {
    let simulator = Simulator::new(state).expect("une décision attend");
    match simulator.root().play(action) {
        Ok(SimStep::Frontier(reasons)) => (
            frontier_value(&view(state, picker(state)), &reasons, action, &normal()),
            reasons,
        ),
        other => panic!("{action:?} devait rendre une frontière : {other:?}"),
    }
}

// C56 — Information cachée : aucune carte bleue, une seule, deux au choix, un artefact ; seul le nombre
// de cartes se voit. Le cristal gagné, sûr, compte.
#[test]
fn ai_mind_read_ignores_hidden_hands() {
    let march = |copy| basic(BasicAction::March, copy);
    let read = |hand: &[CardId], strong: bool| {
        let base = if strong { night(2) } else { day(2) };
        let state = with_hand(&with_hand(&base, A, &[]), B, hand);
        let state = armed(&state, Spell::MindRead);
        let action = cast_action(&state, Spell::MindRead, strong, option_of(BasicColor::Blue));
        let (value, reasons) = frontier_worth(&state, &action);
        let before = note(&view(&state, A), &normal());
        assert!(value > before, "{value} ≤ {before}");
        (value, reasons, decided(&state))
    };
    for strong in [false, true] {
        let none = read(&[march(1), march(2)], strong);
        assert_eq!(none.1, [FrontierReason::OtherPlayer]);
        for hand in [
            [march(1), stamina()],
            [determination(), stamina()],
            [advanced(AdvancedAction::IceBolt), spell(Spell::Snowstorm)],
        ] {
            assert_eq!(read(&hand, strong), none, "{hand:?}");
        }
    }
}

// C56 — Le tirage du cristal perdu ne se lit pas : la même partie reprise avec un générateur plus ou
// moins avancé donne le même choix, pas le même cristal.
#[test]
fn ai_meltdown_ignores_the_generator() {
    let config = GameConfig {
        heroes: vec![Hero::Arythea, Hero::Norowas],
        ..GameConfig::solo(7, blitz(), Hero::Arythea)
    };
    let seats = || -> Vec<Box<dyn Player>> {
        (0..2)
            .map(|_| Box::new(HeuristicPlayer::new(1, normal())) as Box<dyn Player>)
            .collect()
    };
    let mut started = GameRunner::new(config, seats());
    while !started
        .log()
        .entries()
        .iter()
        .any(|entry| matches!(entry.event, Event::TurnStarted { .. }))
    {
        started.step().expect("pas sans erreur");
    }
    let caster = picker(started.state());
    let rival = PlayerId(1 - caster.0);
    let mut log = started.log().clone();
    let mut events: Vec<Event> = started
        .state()
        .hand(caster)
        .iter()
        .map(|&card| Event::CardDiscarded {
            player: caster,
            card,
        })
        .collect();
    events.push(Event::CardDrawn {
        player: caster,
        card: spell(Spell::ManaMeltdown),
    });
    events.push(Event::ManaTokenGained {
        player: caster,
        color: RED,
    });
    events.extend(
        BasicColor::ALL
            .into_iter()
            .map(|color| Event::CrystalGained {
                player: rival,
                color,
            }),
    );
    let decision = log.entries().last().map_or(0, |entry| entry.decision);
    for event in events {
        log.push(decision, event);
    }
    let (mut choices, mut lost) = (Vec::new(), Vec::new());
    for draws in 0..8 {
        let mut rngs = GameRngs::resume(7, &started.rng_positions());
        for _ in 0..draws {
            let _: u32 = rngs.rng(RngUsage::LostCrystal).random();
        }
        let mut game =
            GameRunner::resume(log.clone(), rngs.positions(), seats()).expect("partie reprise");
        game.step().expect("le coup de l'ordinateur");
        let record = game.decision_log().entries().last().expect("une décision");
        choices.push(record.legal_actions[record.chosen].clone());
        lost.extend(
            game.log()
                .entries()
                .iter()
                .filter_map(|entry| match entry.event {
                    Event::CrystalLost { color, .. } => Some(color),
                    _ => None,
                }),
        );
    }
    assert!(
        matches!(choices[0], Action::PlayCard { card, .. } if card == spell(Spell::ManaMeltdown)),
        "{:?}",
        choices[0]
    );
    assert!(choices.iter().all(|choice| *choice == choices[0]));
    assert_eq!(lost.len(), 8);
    assert!(lost.iter().any(|color| *color != lost[0]), "{lost:?}");
}

/// La part du poids `clear` dans la note de fin du tour de A.
fn part_of(state: &GameState, clear: fn(&mut AiParams)) -> f64 {
    let params = normal();
    let mut without = params.clone();
    clear(&mut without);
    let seen = view(state, A);
    turn_end_note(&seen, &params) - turn_end_note(&seen, &without)
}

/// Les tours que A peut encore jouer après celui-ci : sa pioche, par mains entières.
fn turns_ahead(state: &GameState) -> f64 {
    let seen = view(state, A);
    seen.deck_cards.len().div_ceil(seen.hand_limit) as f64
}

// C67 — Carte Mana Claim : sans besoin de mana ce tour, le dé gardé pour les tours suivants.
#[test]
fn ai_claims_mana_for_the_coming_turns() {
    let state = source(&day(2), &[RED, RED, GREEN, WHITE, BLUE]);
    let state = armed(&with_hand(&state, A, &[]), Spell::ManaClaim);
    let promised = |state: &GameState| part_of(state, |params| params.note.future_mana = 0.0);
    assert_eq!(promised(&state), 0.0);
    let (_, _, after) = turn_of(&state);
    let tokens = turns_ahead(&after);
    assert!(tokens >= 2.0, "{tokens}");
    let worth = tokens * normal().note.future_mana;
    assert!((promised(&after) - worth).abs() < 1e-9);
    // Après l'annonce de la fin de la manche, plus de tour à venir.
    assert_eq!(promised(&announced(&after, B)), 0.0);
}

// C68 — Carte Energy Flow : une unité redevenue disponible servira à un tour à venir.
#[test]
fn ai_values_a_ready_unit_for_the_coming_turns() {
    let guards = unit(Unit::UtemGuardsmen, 1);
    let ready = recruited(&day(2), A, guards);
    let tired = spent(&ready, A, guards);
    let part = |state: &GameState| part_of(state, |params| params.note.ready_units = 0.0);
    // Niveau II.
    assert!((part(&ready) - 2.0 * normal().note.ready_units).abs() < 1e-9);
    assert_eq!(part(&tired), 0.0);
    assert_eq!(part(&announced(&ready, B)), 0.0);
}

// C69 — Carte Mind Read : plus un adversaire a de cartes, plus il en défaussera sans doute une.
#[test]
fn ai_counts_the_probable_discard() {
    let march = |copy| basic(BasicAction::March, copy);
    let worth = |hand: &[CardId]| {
        let state = with_hand(&with_hand(&day(2), A, &[]), B, hand);
        let state = armed(&state, Spell::MindRead);
        let action = cast_action(&state, Spell::MindRead, false, option_of(BasicColor::Blue));
        frontier_worth(&state, &action).0
    };
    let setbacks = normal().note.setbacks;
    let one = worth(&[march(1)]);
    let two = worth(&[march(1), march(2)]);
    // 1 − 3/4, puis 1 − 9/16.
    assert!(
        (two - one - setbacks * (0.4375 - 0.25)).abs() < 1e-9,
        "{one} {two}"
    );
}

// Spec #206, A1 à A5 — L'arène joue avec les interactions sur demande, et la commande de rejeu le dit.
#[test]
fn arena_plays_with_interactions() {
    let read = |line: &str| {
        let args: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        match parse(&args) {
            Ok(Command::Run { configs, .. }) => configs,
            other => panic!("{line} : {other:?}"),
        }
    };
    let line = "--scenario blitz-conquest --seats normal,easy";
    assert!(!read(line)[0].interactions);
    assert!(read(&format!("{line} --interactions"))[0].interactions);
    assert!(
        read("--scenario all --interactions")
            .iter()
            .all(|config| config.interactions)
    );
    let seats = vec![SeatSpec::Level(AiLevel::Random); 2];
    let without = ArenaConfig::new(ScenarioId::BlitzConquest, seats);
    let with = ArenaConfig {
        interactions: true,
        ..without.clone()
    };
    assert_eq!(
        game_config(&without, 0).scenario,
        Scenario::blitz_conquest()
    );
    assert_eq!(game_config(&with, 0).scenario, blitz());
    assert!(!replay_command(&without, 0).contains("--interactions"));
    assert!(replay_command(&with, 0).contains(" --interactions"));
}
