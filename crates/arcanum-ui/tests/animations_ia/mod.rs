//! Spec #200 (fil animations) : les coups animés de l'ordinateur (C15 à C19). Les animations se
//! tirent de deux vues successives de son côté public (`ai_move_animations`) ; la session les
//! garde pour l'écran (`GameSession::ai_move`) et en tire la cadence (`ai_hold`, C14).

use super::*;

use arcanum_core::{
    BasicColor, Direction, Hex, OpponentView, OwnedSkill, OwnedUnit, Skill, SkillState, TurnFact,
    Unit, UnitCard,
};
use arcanum_persistance::preferences::AiSpeed;
use arcanum_ui::{
    AI_CARD_FLIGHT, AI_DEPARTURE, AI_PULSE, AI_WALK_STEP, AI_WOUND_STAGGER, AiAnimation,
    AiAnimationKind, AiPace, BoardCamera, BoardInput, GainTarget, HeroMotion, HeroWalk,
    WALK_STEP_SECONDS, ai_animations_end, ai_move_animations, board_screen,
};
use eframe::egui::{Rect, pos2, vec2};

const NORMAL: AiPace = AiPace {
    animations: true,
    speed: AiSpeed::Normal,
    pause: false,
};

fn at(kind: AiAnimationKind, delay: Duration, duration: Duration) -> AiAnimation {
    AiAnimation {
        kind,
        delay,
        duration,
    }
}

fn kinds(animations: &[AiAnimation]) -> Vec<AiAnimationKind> {
    animations.iter().map(|animation| animation.kind).collect()
}

/// Le côté de l'ordinateur juste après qu'il a joué une carte, et le même juste avant.
fn card_played_sides() -> (OpponentView, OpponentView) {
    let (mut session, mut lea) = started();
    play_until(
        &mut session,
        &mut lea,
        |_| {},
        |session| ai_turn(session) && !ai_side(session).play_area.is_empty(),
    );
    let after = ai_side(&session);
    let mut before = after.clone();
    before.play_area.pop();
    before.hand_size += 1;
    (before, after)
}

/// Un côté de l'ordinateur au départ, sans carte jouée.
fn quiet_side() -> OpponentView {
    let session = GameSession::new(config());
    ai_side(&session)
}

fn unit(ready: bool, wounds: u8) -> OwnedUnit {
    OwnedUnit {
        card: UnitCard {
            unit: Unit::Peasants,
            copy: 0,
        },
        ready,
        wounds,
        damaged: false,
        banner: None,
        banner_flipped: false,
    }
}

fn skill(state: SkillState) -> OwnedSkill {
    OwnedSkill {
        skill: Skill::MotivationTovak,
        state,
    }
}

// Spec #200, C15 : la carte jouée par l'ordinateur vole de sa main masquée vers sa zone de jeu,
// le temps d'un vol (spec #98) ; le coup suivant attend la fin du vol (C14).
#[test]
fn ai_card_flies_to_play_area() {
    let (before, after) = card_played_sides();
    let card = after.play_area.last().expect("carte jouée").card;
    assert_eq!(
        ai_move_animations(&before, &after, 0, 0, NORMAL),
        vec![at(
            AiAnimationKind::CardPlayed { card },
            Duration::ZERO,
            AI_CARD_FLIGHT
        )]
    );

    let (mut session, mut lea) = started();
    play_until(
        &mut session,
        &mut lea,
        |_| {},
        |session| last_ai_move(session).is_some_and(|events| plays_card(&events)),
    );
    let record = session.ai_move().expect("coup animé de l'ordinateur");
    assert_eq!(record.player, AI);
    let played = ai_side(&session)
        .play_area
        .last()
        .expect("carte jouée")
        .card;
    assert!(
        kinds(&record.animations).contains(&AiAnimationKind::CardPlayed { card: played }),
        "{record:?}"
    );
    assert_eq!(session.ai_hold(), ai_animations_end(&record.animations));
}

// Spec #200, C15 : en phase de mouvement, les cartes volent d'abord, puis la figurine suit son
// trajet case par case (spec 075) ; la session anime le trajet de l'ordinateur.
#[test]
fn ai_walk_follows_its_cards() {
    let (before, after) = card_played_sides();
    let card = after.play_area.last().expect("carte jouée").card;
    assert_eq!(
        ai_move_animations(&before, &after, 2, 0, NORMAL),
        vec![
            at(
                AiAnimationKind::CardPlayed { card },
                Duration::ZERO,
                AI_CARD_FLIGHT
            ),
            at(
                AiAnimationKind::Walk { steps: 2 },
                AI_CARD_FLIGHT,
                AI_WALK_STEP * 2
            ),
        ]
    );

    let (mut session, mut lea) = started();
    play_until(
        &mut session,
        &mut lea,
        |_| {},
        |session| {
            last_ai_move(session).is_some_and(|events| {
                events
                    .iter()
                    .any(|event| matches!(event, Event::HeroMoved { player, .. } if *player == AI))
            })
        },
    );
    let (id, path) = session.last_walk().expect("trajet de l'ordinateur");
    assert_eq!(path.last().copied(), ai_side(&session).figure);
    let steps = path.len() - 1;
    let record = session.ai_move().expect("coup animé de l'ordinateur");
    assert_eq!(record.walk, Some(id));
    assert!(
        kinds(&record.animations).contains(&AiAnimationKind::Walk { steps }),
        "{record:?}"
    );
    assert_eq!(session.ai_hold(), ai_animations_end(&record.animations));
}

// Spec #523, C8 : à chaque vitesse, le coup suivant attend la fin de la marche, ni plus ni moins.
#[test]
fn ai_walk_lasts_as_long_as_the_figure_walks() {
    let side = quiet_side();
    let demo = support::demo_board();
    let first = Hex::ORIGIN;
    let path = [first, first.neighbor(Direction::E), Hex::new(2, 0)];
    let camera = BoardCamera::initial(&demo.map, board_area());
    for speed in [AiSpeed::Slow, AiSpeed::Normal, AiSpeed::Fast] {
        let pace = AiPace { speed, ..NORMAL };
        let end = ai_animations_end(&ai_move_animations(&side, &side, 2, 0, pace)).as_secs_f64();
        let motion = |time: f64| {
            let input = BoardInput {
                figure: path.last().copied(),
                hero: Some(Hero::Tovak),
                viewer: AI,
                time,
                walk: Some(HeroWalk {
                    path: &path,
                    started: 0.0,
                    walker: AI,
                    step_seconds: WALK_STEP_SECONDS * pace.factor(),
                }),
                ..support::map_input(&demo.map, camera, board_area(), None)
            };
            let board = board_screen(&input, &french());
            let mut motions = board.overlays.iter().filter_map(|overlay| overlay.motion);
            motions.next().map(|(_, motion)| motion)
        };
        let before = motion(end - 0.01);
        assert!(
            matches!(before, Some(HeroMotion::Walk(_))),
            "{speed:?} : {before:?}"
        );
        assert_eq!(motion(end + 0.001), Some(HeroMotion::Rest), "{speed:?}");
    }
}

fn board_area() -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0))
}

// Spec #200, C16 : une unité activée (prête puis épuisée) pulse brièvement.
#[test]
fn ai_unit_activation_pulses() {
    let mut before = quiet_side();
    before.units = vec![unit(true, 0), unit(true, 0)];
    let mut after = before.clone();
    after.units[1].ready = false;
    assert_eq!(
        ai_move_animations(&before, &after, 0, 0, NORMAL),
        vec![at(
            AiAnimationKind::UnitPulse {
                index: 1,
                wounded: false
            },
            Duration::ZERO,
            AI_PULSE
        )]
    );
}

// Spec #200, C16 : une unité blessée pulse de même, en rouge.
#[test]
fn ai_unit_wound_pulses() {
    let mut before = quiet_side();
    before.units = vec![unit(true, 0)];
    let mut after = before.clone();
    after.units[0].wounds = 1;
    assert_eq!(
        kinds(&ai_move_animations(&before, &after, 0, 0, NORMAL)),
        vec![AiAnimationKind::UnitPulse {
            index: 0,
            wounded: true
        }]
    );
}

// Spec #200, C16 : une compétence utilisée s'anime comme une unité activée.
#[test]
fn ai_skill_use_pulses() {
    let mut before = quiet_side();
    before.skills = vec![skill(SkillState::Ready)];
    let mut after = before.clone();
    after.skills[0].state = SkillState::UsedThisTurn;
    assert_eq!(
        ai_move_animations(&before, &after, 0, 0, NORMAL),
        vec![at(
            AiAnimationKind::SkillPulse {
                skill: Skill::MotivationTovak
            },
            Duration::ZERO,
            AI_PULSE
        )]
    );
}

// Spec #200, C16 : les Blessures reçues en main volent vers sa main masquée, l'une après l'autre
// (spec #277, C31).
#[test]
fn ai_wounds_fly_to_hidden_hand() {
    let before = quiet_side();
    let mut after = before.clone();
    after.hand_size += 2;
    after.turn_facts.push(TurnFact::WoundsTaken { count: 2 });
    assert_eq!(
        ai_move_animations(&before, &after, 0, 0, NORMAL),
        vec![at(
            AiAnimationKind::WoundsToHand { count: 2 },
            Duration::ZERO,
            AI_CARD_FLIGHT + AI_WOUND_STAGGER
        )]
    );
}

// Spec #200, C17 : le combat de l'ordinateur se lit comme un tour : ses unités pulsent, puis les
// ennemis vaincus partent du plateau (spec #5).
#[test]
fn ai_combat_reads_like_a_turn() {
    let mut before = quiet_side();
    before.units = vec![unit(true, 0)];
    let mut after = before.clone();
    after.units[0].ready = false;
    after.turn_facts.push(TurnFact::EnemiesDefeated {
        enemies: Vec::new(),
        fame: 3,
    });
    assert_eq!(
        ai_move_animations(&before, &after, 0, 2, NORMAL),
        vec![
            at(
                AiAnimationKind::UnitPulse {
                    index: 0,
                    wounded: false
                },
                Duration::ZERO,
                AI_PULSE
            ),
            at(AiAnimationKind::EnemiesDepart, AI_PULSE, AI_DEPARTURE),
        ]
    );
}

// Spec #200, C18 : chaque gain vole vers sa place : unité, compétence, cristal.
#[test]
fn ai_gains_fly_to_destination() {
    let before = quiet_side();
    let mut after = before.clone();
    after.units.push(unit(true, 0));
    after.skills.push(skill(SkillState::Ready));
    after.turn_facts.push(TurnFact::CrystalGained {
        color: BasicColor::Red,
    });
    let expected = vec![
        AiAnimationKind::Gain {
            target: GainTarget::Unit,
        },
        AiAnimationKind::Gain {
            target: GainTarget::Skill,
        },
        AiAnimationKind::Gain {
            target: GainTarget::Crystal(BasicColor::Red),
        },
    ];
    let animations = ai_move_animations(&before, &after, 0, 0, NORMAL);
    assert_eq!(kinds(&animations), expected);
    // L'un après l'autre, le temps d'un vol chacun.
    for (rank, animation) in animations.iter().enumerate() {
        assert_eq!(animation.delay, AI_CARD_FLIGHT * rank as u32);
        assert_eq!(animation.duration, AI_CARD_FLIGHT);
    }
}

// Spec #200, C18 : une carte gagnée vole vers le compte du deck.
#[test]
fn ai_card_gain_flies_to_deck() {
    let (_, side) = card_played_sides();
    let card = side.play_area[0].card;
    let mut after = side.clone();
    after.turn_facts.push(TurnFact::CardGained { card });
    assert_eq!(
        kinds(&ai_move_animations(&side, &after, 0, 0, NORMAL)),
        vec![AiAnimationKind::Gain {
            target: GainTarget::Deck
        }]
    );
}

// Spec #200, C19 : Lente, Normale, Rapide multiplient les durées des animations de l'ordinateur
// par 2, 1 et 0,5 ; la cadence suit (C14).
#[test]
fn ai_speed_scales_ai_animations() {
    let (before, after) = card_played_sides();
    let normal = ai_move_animations(&before, &after, 2, 0, NORMAL);
    for (speed, factor) in [(AiSpeed::Slow, 2.0), (AiSpeed::Fast, 0.5)] {
        let pace = AiPace {
            animations: true,
            speed,
            pause: false,
        };
        assert_eq!(pace.factor(), factor);
        let scaled = ai_move_animations(&before, &after, 2, 0, pace);
        assert_eq!(kinds(&scaled), kinds(&normal));
        for (scaled, normal) in scaled.iter().zip(&normal) {
            assert_eq!(scaled.delay, normal.delay.mul_f64(factor));
            assert_eq!(scaled.duration, normal.duration.mul_f64(factor));
        }
    }

    let slow = AiPace {
        animations: true,
        speed: AiSpeed::Slow,
        pause: false,
    };
    let mut session = GameSession::new(config()).with_ai_pace(slow);
    session.run_frame();
    let mut lea = RandomPlayer::new(5);
    play_until(
        &mut session,
        &mut lea,
        |_| {},
        |session| last_ai_move(session).is_some_and(|events| plays_card(&events)),
    );
    let record = session.ai_move().expect("coup animé de l'ordinateur");
    assert_eq!(record.factor, 2.0);
    assert!(session.ai_hold() >= AI_CARD_FLIGHT * 2, "{record:?}");
    assert_eq!(session.ai_hold(), ai_animations_end(&record.animations));
}

// Spec #200, C19 : préférence « Animations » décochée, aucune animation : ses coups s'enchaînent
// sans attendre et sa figurine est posée directement sur sa case.
#[test]
fn ai_without_animations_plays_at_once() {
    let (before, after) = card_played_sides();
    let off = AiPace {
        animations: false,
        speed: AiSpeed::Normal,
        pause: false,
    };
    assert_eq!(ai_move_animations(&before, &after, 2, 1, off), Vec::new());

    let mut session = GameSession::new(config()).with_ai_pace(off);
    session.run_frame();
    let mut lea = RandomPlayer::new(5);
    let mut ai_walked = false;
    play_until(
        &mut session,
        &mut lea,
        |session| {
            assert_eq!(session.ai_hold(), Duration::ZERO, "rien n'attend");
            assert!(
                session
                    .ai_move()
                    .is_none_or(|record| record.animations.is_empty()),
                "aucune animation"
            );
        },
        |session| {
            ai_walked |= last_ai_move(session).is_some_and(|events| {
                events
                    .iter()
                    .any(|event| matches!(event, Event::HeroMoved { player, .. } if *player == AI))
            });
            ai_walked && !ai_turn(session)
        },
    );
}

// Issue #311 : le ralenti des captures (`ARCANUM_ANIMATION_SCALE`) ralentit aussi la cadence de
// l'ordinateur, pour que ses animations ralenties finissent avant son coup suivant.
#[test]
fn slow_motion_slows_ai_pace() {
    let mut session = GameSession::new(config())
        .with_ai_pace(no_pause())
        .with_ai_slow_motion(3.0);
    session.run_frame();
    let mut lea = RandomPlayer::new(5);
    play_until(
        &mut session,
        &mut lea,
        |_| {},
        |session| last_ai_move(session).is_some_and(|events| plays_card(&events)),
    );
    let record = session.ai_move().expect("coup animé de l'ordinateur");
    assert_eq!(
        record.factor, 1.0,
        "les durées gardées restent à vitesse Normale"
    );
    assert_eq!(
        session.ai_hold(),
        ai_animations_end(&record.animations).mul_f64(3.0)
    );
}
