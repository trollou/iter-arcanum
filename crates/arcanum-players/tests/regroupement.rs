//! Spec #300 : regroupement des actions équivalentes pour les joueurs automatiques (C1 à C16h,
//! L1 à L4). Les actions légales sont écrites par le test, sauf pour la fin du tour, prises de
//! `legal_actions` sur un état arrangé.

use arcanum_core::{
    Action, AdvancedAction, BasicAction, BasicColor, CardId, CardPlay, DeedCard, DieSetting,
    DuelTarget, Enemy, GameState, Hero, Hex, ManaColor, ManaPayment, Player, PlayerView,
    SidewaysEffect, Spell, TimeOfDay, Unit, UnitCard, WoundPile, apply, legal_actions, view,
};
use arcanum_players::RandomPlayer;
use arcanum_players::grouping::{
    ActionGroup, GroupingRules, canonical_action, group_actions, group_actions_with,
};

#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;
use arene::*;

use BasicAction::*;

const BLUE: ManaColor = ManaColor::Basic(BasicColor::Blue);
const RED: ManaColor = ManaColor::Basic(BasicColor::Red);

/// La vue d'une partie réelle (bac à sable, `hero`), main et Source remplacées.
fn view_with(hero: Hero, hand: &[CardId], source: &[ManaColor]) -> PlayerView {
    let state = Sandbox {
        hero,
        figure: Some(Hex::ORIGIN),
        hand: hand.to_vec(),
        dice: source.to_vec(),
        ..Sandbox::default()
    }
    .state();
    let mut view = view(&state, SOLO);
    view.hand = hand.to_vec();
    view.source = source.to_vec();
    view
}

fn plain_view(hand: &[CardId]) -> PlayerView {
    view_with(Hero::Tovak, hand, &[RED, BLUE, BLUE])
}

fn play(card: CardId, play: CardPlay) -> Action {
    Action::PlayCard { card, play }
}

fn basic_play(option: u8) -> CardPlay {
    CardPlay::Basic {
        option,
        discard: None,
        mana: None,
        with: None,
        gain: None,
        die: None,
    }
}

fn strong_play(mana: ManaPayment, set_dice: [Option<DieSetting>; 2]) -> CardPlay {
    CardPlay::Strong {
        option: 0,
        discard: None,
        mana,
        set_dice,
        with: None,
        extra_mana: None,
        gain: None,
    }
}

fn end(discard: &[CardId]) -> Action {
    Action::EndTurn {
        discard: discard.to_vec(),
        reclaim: None,
        glade: None,
        steady_tempo: false,
    }
}

fn members(groups: &[ActionGroup]) -> Vec<Vec<usize>> {
    groups.iter().map(|group| group.members.clone()).collect()
}

fn representatives(groups: &[ActionGroup]) -> Vec<usize> {
    groups.iter().map(|group| group.representative).collect()
}

/// Les fins de tour gardées par le regroupement, d'après les actions légales de `state`.
fn kept_end_turns(state: &GameState) -> Vec<Action> {
    let legal = legal_actions(state, SOLO);
    let view = view(state, SOLO);
    group_actions(&view, &legal)
        .iter()
        .map(|group| legal[group.representative].clone())
        .filter(|action| matches!(action, Action::EndTurn { .. }))
        .collect()
}

fn discard_of(action: &Action) -> Vec<CardId> {
    match action {
        Action::EndTurn { discard, .. } => discard.clone(),
        _ => panic!("pas une fin de tour : {action:?}"),
    }
}

fn hand_state(hero: Hero, hand: &[CardId]) -> GameState {
    Sandbox {
        hero,
        figure: Some(Hex::ORIGIN),
        hand: hand.to_vec(),
        ..Sandbox::default()
    }
    .state()
}

// --- Clé canonique ---

// C1 — spec 013 : deux exemplaires de Marche se valent. De côté pour l'Influence, que l'option de
// base ne domine pas (D8).
#[test]
fn card_copies_are_grouped() {
    let (m1, m2) = (card(March, 1), card(March, 2));
    let view = plain_view(&[m1, m2]);
    let legal = [
        play(m1, basic_play(0)),
        play(m2, basic_play(0)),
        play(m1, CardPlay::Sideways(SidewaysEffect::Influence)),
        play(m2, CardPlay::Sideways(SidewaysEffect::Influence)),
    ];
    let groups = group_actions(&view, &legal);
    assert_eq!(representatives(&groups), [0, 2]);
    assert_eq!(members(&groups), [vec![0, 1], vec![2, 3]]);
}

// C2 — MKUE p. 5, *Using mana* 3 : deux dés de même face se valent.
#[test]
fn same_face_dice_are_grouped() {
    let stamina = card(Stamina, 1);
    let view = view_with(Hero::Tovak, &[stamina], &[BLUE, ManaColor::Gold, BLUE, RED]);
    let legal: Vec<Action> = [
        ManaPayment::Die(0),
        ManaPayment::Die(2),
        ManaPayment::Die(1),
        ManaPayment::Crystal,
        ManaPayment::Token,
    ]
    .into_iter()
    .map(|mana| play(stamina, strong_play(mana, [None; 2])))
    .collect();
    let groups = group_actions(&view, &legal);
    assert_eq!(members(&groups), [vec![0, 1], vec![2], vec![3], vec![4]]);
}

// C3 — les listes sans ordre et les dés de même face ont la même forme canonique.
#[test]
fn unordered_lists_and_dice_are_canonical() {
    let view = view_with(
        Hero::Tovak,
        &[card(March, 1), card(Rage, 1)],
        &[BLUE, ManaColor::Gold, BLUE, RED],
    );
    let same = |a: Action, b: Action| {
        assert_eq!(
            canonical_action(&view, &a),
            canonical_action(&view, &b),
            "{a:?} / {b:?}"
        );
    };
    same(
        end(&[card(March, 1), card(Rage, 1)]),
        end(&[card(Rage, 1), card(March, 2)]),
    );
    same(
        Action::ManaSearch { dice: vec![0] },
        Action::ManaSearch { dice: vec![2] },
    );
    same(Action::StealDie { die: 0 }, Action::StealDie { die: 2 });
    assert_ne!(
        canonical_action(&view, &Action::StealDie { die: 0 }),
        canonical_action(&view, &Action::StealDie { die: 3 })
    );
}

// C4 — la carte jouée par Concentration renforcée, imbriquée, est réunie aussi.
#[test]
fn nested_cards_are_grouped() {
    let (concentration, m1, m2) = (card(Concentration, 1), card(March, 1), card(March, 2));
    let view = plain_view(&[concentration, m1, m2]);
    let with = |card| CardPlay::Strong {
        option: 0,
        discard: None,
        mana: ManaPayment::Crystal,
        set_dice: [None; 2],
        with: Some(arcanum_core::BoostTarget {
            card,
            option: 0,
            discard: None,
            set_dice: [None; 2],
        }),
        extra_mana: None,
        gain: None,
    };
    let legal = [play(concentration, with(m1)), play(concentration, with(m2))];
    assert_eq!(members(&group_actions(&view, &legal)), [vec![0, 1]]);
}

fn peasants(copy: u8) -> UnitCard {
    UnitCard {
        unit: Unit::Peasants,
        copy,
    }
}

fn foresters(copy: u8) -> UnitCard {
    UnitCard {
        unit: Unit::Foresters,
        copy,
    }
}

// C5b — revue de Mathieu : deux exemplaires d'une unité de l'offre se valent.
#[test]
fn offer_unit_copies_are_grouped() {
    let view = plain_view(&[]);
    let recruit = |unit, disband| Action::RecruitUnit {
        unit,
        disband,
        bonds: false,
    };
    let legal = [recruit(peasants(0), None), recruit(peasants(1), None)];
    assert_eq!(group_actions(&view, &legal).len(), 1);
    let legal = [
        recruit(peasants(0), Some(foresters(0))),
        recruit(peasants(1), Some(foresters(0))),
        recruit(peasants(0), Some(peasants(5))),
        recruit(peasants(1), Some(peasants(5))),
    ];
    assert_eq!(group_actions(&view, &legal).len(), 2);
}

// C5 — unités possédées, ennemis, cases et options restent distincts.
#[test]
fn distinct_actions_stay_apart() {
    let rage = card(Rage, 1);
    let view = plain_view(&[rage]);
    let activate = |unit| Action::ActivateUnit {
        unit,
        ability: 0,
        option: 0,
        mana: Vec::new(),
        target: None,
        enemy: None,
        leadership: false,
    };
    let legal = [
        activate(peasants(0)),
        activate(peasants(1)),
        Action::DeclareBlock {
            target: token(Enemy::Prowlers, 0),
        },
        Action::DeclareBlock {
            target: token(Enemy::Prowlers, 1),
        },
        Action::MoveHero { to: PLAIN_W },
        Action::MoveHero { to: PLAIN_SW },
        play(rage, basic_play(0)),
        play(rage, basic_play(1)),
    ];
    assert_eq!(group_actions(&view, &legal).len(), legal.len());
}

// C7 — le même appel donne les mêmes choix ; renuméroter les exemplaires n'y change rien.
#[test]
fn grouping_is_deterministic() {
    let legal_of = |march: CardId| {
        vec![
            play(march, basic_play(0)),
            play(card(March, 3), basic_play(0)),
            play(march, CardPlay::Sideways(SidewaysEffect::Influence)),
            end(&[march]),
        ]
    };
    let view = plain_view(&[card(March, 1), card(March, 3)]);
    let legal = legal_of(card(March, 1));
    assert_eq!(group_actions(&view, &legal), group_actions(&view, &legal));
    let renumbered = plain_view(&[card(March, 2), card(March, 3)]);
    assert_eq!(
        group_actions(&view, &legal).len(),
        group_actions(&renumbered, &legal_of(card(March, 2))).len()
    );
}

// --- Règle des dés posés ---

fn set(die: u8, color: BasicColor) -> Option<DieSetting> {
    Some(DieSetting { die, color })
}

/// Source de C8 : rouge, noir, bleu, bleu.
fn c8_source() -> Vec<ManaColor> {
    vec![RED, ManaColor::Black, BLUE, BLUE]
}

fn mana_draw_legal(draw: CardId) -> Vec<Action> {
    (0..4)
        .flat_map(|die| {
            BasicColor::ALL.map(move |color| {
                play(
                    draw,
                    strong_play(ManaPayment::Crystal, [set(die, color), None]),
                )
            })
        })
        .collect()
}

fn set_dice_of(action: &Action) -> Vec<DieSetting> {
    match action {
        Action::PlayCard {
            play: CardPlay::Strong { set_dice, .. },
            ..
        } => set_dice.iter().flatten().copied().collect(),
        _ => panic!("pas de dés posés : {action:?}"),
    }
}

// C8 — carte Mana Draw : réunies par couleur ; le dé de la couleur visée, sinon le noir de jour.
#[test]
fn set_dice_grouped_by_color() {
    let draw = card(ManaDraw, 1);
    let view = view_with(Hero::Tovak, &[draw], &c8_source());
    let legal = mana_draw_legal(draw);
    let groups = group_actions(&view, &legal);
    assert_eq!(groups.len(), 4, "{groups:?}");
    let chosen = |color| {
        groups
            .iter()
            .map(|group| set_dice_of(&legal[group.representative])[0])
            .find(|setting| setting.color == color)
            .expect("un choix par couleur")
    };
    assert_eq!(view.source[usize::from(chosen(BasicColor::Blue).die)], BLUE);
    assert_eq!(
        chosen(BasicColor::Green).die,
        1,
        "le dé noir, inutilisable de jour"
    );
    assert!(
        groups
            .iter()
            .all(|group| group.members.contains(&group.representative))
    );
}

// C9 — carte Mana Pull : deux dés, réunis par paire de couleurs sans ordre.
#[test]
fn two_dice_grouped_by_color_pair() {
    let pull = card(ManaPull, 1);
    let view = view_with(Hero::Arythea, &[pull], &c8_source());
    let mut legal = Vec::new();
    for first in 0..4u8 {
        for second in first + 1..4 {
            for a in BasicColor::ALL {
                for b in BasicColor::ALL {
                    legal.push(play(
                        pull,
                        strong_play(ManaPayment::Crystal, [set(first, a), set(second, b)]),
                    ));
                }
            }
        }
    }
    let groups = group_actions(&view, &legal);
    assert_eq!(groups.len(), 10, "{groups:?}");
    let blue_blue = groups
        .iter()
        .map(|group| set_dice_of(&legal[group.representative]))
        .find(|dice| dice.iter().all(|s| s.color == BasicColor::Blue))
        .expect("la paire bleu, bleu");
    let mut dice: Vec<u8> = blue_blue.iter().map(|s| s.die).collect();
    dice.sort_unstable();
    assert_eq!(dice, [2, 3]);
}

// --- Règle de défausse ---

// C10 — MKUE p. 11, 7.a : une carte jouée, la fin gardée ne défausse rien.
#[test]
fn ordinary_end_keeps_hand() {
    let hand = [
        card(March, 1),
        card(Rage, 1),
        card(Stamina, 1),
        card(Determination, 1),
    ];
    let state = done(&hand_state(Hero::Tovak, &hand), sideways(hand[3]));
    let legal_ends = legal_actions(&state, SOLO)
        .into_iter()
        .filter(|a| matches!(a, Action::EndTurn { .. }))
        .count();
    assert_eq!(legal_ends, 8);
    assert_eq!(kept_end_turns(&state), [end(&[])]);
}

// C11 — MKUE p. 6, 5.a et 7.a : tour minimum et repos standard.
#[test]
fn rest_discards_least_useful_and_all_wounds() {
    let (march, rage) = (card(March, 1), card(Rage, 1));
    let state = hand_state(Hero::Tovak, &[march, rage, wound(1), wound(2)]);
    let kept: Vec<Vec<CardId>> = kept_end_turns(&state).iter().map(discard_of).collect();
    assert_eq!(kept, [vec![march], vec![march, wound(1), wound(2)]]);
}

// C12 — D4 : action de base, puis action avancée, puis sort.
#[test]
fn least_useful_order() {
    let spell = CardId::new(DeedCard::Spell(Spell::ALL[0]), 1);
    let advanced = CardId::new(DeedCard::Advanced(AdvancedAction::ALL[0]), 1);
    let march = card(March, 1);
    let state = hand_state(Hero::Tovak, &[spell, advanced, march, wound(1)]);
    let rest = kept_end_turns(&state)
        .iter()
        .map(discard_of)
        .find(|discard| discard.contains(&wound(1)))
        .expect("un repos gardé");
    assert_eq!(rest, [march, wound(1)]);
}

// C13 — MKUE p. 6, 7.a : repos prolongé.
#[test]
fn slow_recovery_kept() {
    let state = hand_state(Hero::Tovak, &[wound(1), wound(2)]);
    let kept: Vec<Vec<CardId>> = kept_end_turns(&state).iter().map(discard_of).collect();
    assert_eq!(kept, [vec![wound(1)]]);
}

fn glade_of(action: &Action) -> Option<WoundPile> {
    match action {
        Action::EndTurn { glade, .. } => *glade,
        _ => None,
    }
}

// C14 — MKUE p. 11, 4.a : sur la clairière, la Blessure est toujours jetée, de la main d'abord.
#[test]
fn glade_always_throws_wound() {
    let hand = vec![
        card(March, 1),
        card(Rage, 1),
        card(Determination, 1),
        wound(1),
    ];
    let at_glade = Adventure {
        figure: GLADE,
        hand,
        ..Adventure::default()
    }
    .state();
    let state = done(&at_glade, sideways(card(March, 1)));
    let kept = kept_end_turns(&state);
    let ordinary = kept
        .iter()
        .find(|a| discard_of(a).is_empty())
        .expect("fin ordinaire");
    assert_eq!(glade_of(ordinary), Some(WoundPile::Hand));
    assert_best_glade(&state, &kept);

    let discarded = apply(
        at_glade,
        &arcanum_core::Event::CardDiscarded {
            player: SOLO,
            card: wound(1),
        },
    );
    let state = done(&discarded, sideways(card(March, 1)));
    let kept = kept_end_turns(&state);
    let ordinary = kept
        .iter()
        .find(|a| discard_of(a).is_empty())
        .expect("fin ordinaire");
    assert_eq!(glade_of(ordinary), Some(WoundPile::DiscardPile));
    assert_best_glade(&state, &kept);
}

/// Chaque fin gardée jette la Blessure si une fin légale de même défausse le permet : de la main
/// d'abord, sinon de la défausse.
fn assert_best_glade(state: &GameState, kept: &[Action]) {
    let rank = |glade: Option<WoundPile>| match glade {
        Some(WoundPile::Hand) => 0,
        Some(WoundPile::DiscardPile) => 1,
        None => 2,
    };
    let legal = legal_actions(state, SOLO);
    for action in kept {
        let best = legal
            .iter()
            .filter(|other| {
                matches!(other, Action::EndTurn { .. }) && discard_of(other) == discard_of(action)
            })
            .map(|other| rank(glade_of(other)))
            .min();
        assert_eq!(best, Some(rank(glade_of(action))), "{action:?}");
    }
}

// C15 — spec 052 : Temporisation jouée, chaque fin gardée l'est deux fois.
#[test]
fn steady_tempo_both_kept() {
    let steady = CardId::new(DeedCard::Advanced(AdvancedAction::SteadyTempo), 1);
    let state = hand_state(Hero::Tovak, &[steady, card(March, 1), card(Rage, 1)]);
    let state = done(&state, basic(steady));
    let kept = kept_end_turns(&state);
    let tempo: Vec<bool> = kept
        .iter()
        .map(|a| match a {
            Action::EndTurn { steady_tempo, .. } => *steady_tempo,
            _ => unreachable!(),
        })
        .collect();
    assert_eq!(tempo, [false, true], "{kept:?}");
    assert!(kept.iter().all(|a| discard_of(a).is_empty()));
}

fn reclaims(kept: &[Action]) -> Vec<Option<CardId>> {
    let mut reclaims: Vec<Option<CardId>> = kept
        .iter()
        .map(|a| match a {
            Action::EndTurn { reclaim, .. } => *reclaim,
            _ => unreachable!(),
        })
        .collect();
    reclaims.sort();
    reclaims.dedup();
    reclaims
}

// C16 — spec 025 : reprise d'Euphorie cristalline par une Blessure (renforcée), sinon par la
// carte la moins utile.
#[test]
fn crystal_joy_reclaims_least_useful() {
    let (joy, march, rage) = (card(CrystalJoy, 1), card(March, 1), card(Rage, 1));
    let with_crystal = |color| {
        apply(
            hand_state(Hero::Goldyx, &[joy, rage, march, wound(1)]),
            &arcanum_core::Event::CrystalGained {
                player: SOLO,
                color,
            },
        )
    };
    let strong = done(
        &with_crystal(BasicColor::Blue),
        play(joy, strong_play(ManaPayment::Crystal, [None; 2])),
    );
    assert_eq!(reclaims(&kept_end_turns(&strong)), [None, Some(wound(1))]);
    let paid_basic = CardPlay::Basic {
        option: 0,
        discard: None,
        mana: Some(ManaPayment::Crystal),
        with: None,
        gain: None,
        die: None,
    };
    let weak = done(&with_crystal(BasicColor::Red), play(joy, paid_basic));
    assert_eq!(reclaims(&kept_end_turns(&weak)), [None, Some(rage)]);
}

// L4 — repli : aucune fin légale ne suit la règle, la première est gardée.
#[test]
fn end_turn_fallback() {
    let (march, rage) = (card(March, 1), card(Rage, 1));
    let view = plain_view(&[march, rage]);
    let legal = [
        end(&[march, rage]),
        end(&[rage, march]),
        Action::AnnounceEndOfRound,
    ];
    let groups = group_actions(&view, &legal);
    assert_eq!(members(&groups), [vec![0], vec![2]]);
}

// --- Règle du soin ---

// C16b — MKUE p. 11, *Wounds and Healing* 1.c : les points de soin se dépensent avant la fin du
// tour ou un combat.
#[test]
fn unspent_healing_prunes_turn_end() {
    let view = plain_view(&[card(Tranquility, 1), wound(1)]);
    let heal = Action::SpendHealing {
        on: arcanum_core::HealingTarget::Wound,
    };
    let challenge = Action::Challenge { enemy: ORCS_2 };
    let legal = [
        end(&[]),
        challenge.clone(),
        heal,
        Action::MoveHero { to: PLAIN_W },
    ];
    assert_eq!(representatives(&group_actions(&view, &legal)), [2, 3]);
    let healed = [end(&[]), challenge];
    assert_eq!(group_actions(&view, &healed).len(), 2);
}

// C16c — sans `SpendHealing` légale, rien n'est écarté.
#[test]
fn useless_healing_prunes_nothing() {
    let view = plain_view(&[card(March, 1)]);
    let legal = [
        Action::Challenge { enemy: ORCS_2 },
        Action::StartCombat,
        Action::EnterAdventureSite,
    ];
    assert_eq!(group_actions(&view, &legal).len(), 3);
}

// L4b — la `SpendHealing` reste seule.
#[test]
fn healing_alone_is_a_choice() {
    let view = plain_view(&[wound(1)]);
    let legal = [
        Action::StartCombat,
        Action::SpendHealing {
            on: arcanum_core::HealingTarget::Wound,
        },
    ];
    assert_eq!(representatives(&group_actions(&view, &legal)), [1]);
}

// --- Autres actions dominées ---

// C16d — `basic_actions.ron` : Marche de base (Mouvement 2) domine Marche de côté Mouvement ;
// Rage de base (Parade 2) domine Rage de côté Parade.
#[test]
fn sideways_dominated_by_basic() {
    let (march, rage) = (card(March, 1), card(Rage, 1));
    let view = plain_view(&[march, rage]);
    let legal = [
        play(march, basic_play(0)),
        play(march, CardPlay::Sideways(SidewaysEffect::Move)),
        play(march, CardPlay::Sideways(SidewaysEffect::Influence)),
    ];
    assert_eq!(representatives(&group_actions(&view, &legal)), [0, 2]);
    let legal = [
        play(rage, basic_play(1)),
        play(rage, CardPlay::Sideways(SidewaysEffect::Block)),
        play(rage, CardPlay::Sideways(SidewaysEffect::Attack)),
    ];
    assert_eq!(representatives(&group_actions(&view, &legal)), [0, 2]);
}

// C16e — MKUE p. 11, 5.d : une unité gratuite, avec un jeton libre, n'est pas refusée.
#[test]
fn decline_unit_reward_dominated() {
    let view = plain_view(&[]);
    let take = |disband| Action::TakeUnitReward {
        unit: peasants(0),
        disband,
    };
    let legal = [take(None), Action::DeclineUnitReward];
    assert_eq!(representatives(&group_actions(&view, &legal)), [0]);
    let legal = [take(Some(foresters(0))), Action::DeclineUnitReward];
    assert_eq!(group_actions(&view, &legal).len(), 2);
}

// C16f — MKUE p. 12, 5.c : les dégâts assignables ne sont pas perdus.
#[test]
fn end_duel_damage_dominated() {
    let view = plain_view(&[]);
    let legal = [
        Action::AssignDuelDamage {
            target: DuelTarget::Hero,
        },
        Action::EndDuelDamage,
    ];
    assert_eq!(representatives(&group_actions(&view, &legal)), [0]);
    assert_eq!(
        representatives(&group_actions(&view, &[Action::EndDuelDamage])),
        [0]
    );
}

// --- Règles débrayables et joueur aléatoire ---

// C16g — D9 : sans la règle de défausse ni celle des dés posés.
#[test]
fn rules_can_be_disabled() {
    let hand = [
        card(March, 1),
        card(Rage, 1),
        card(Stamina, 1),
        card(Determination, 1),
    ];
    let state = done(&hand_state(Hero::Tovak, &hand), sideways(hand[3]));
    let legal = legal_actions(&state, SOLO);
    let view_now = view(&state, SOLO);
    let ends = group_actions_with(&view_now, &legal, &GroupingRules::EXACT)
        .iter()
        .filter(|group| matches!(legal[group.representative], Action::EndTurn { .. }))
        .count();
    assert_eq!(ends, 8);

    let draw = card(ManaDraw, 1);
    let view = view_with(Hero::Tovak, &[draw], &c8_source());
    let groups = group_actions_with(&view, &mana_draw_legal(draw), &GroupingRules::EXACT);
    assert_eq!(groups.len(), 12, "3 faces × 4 couleurs");

    let (m1, m2) = (card(March, 1), card(March, 2));
    let view = plain_view(&[m1, m2]);
    let legal = [play(m1, basic_play(0)), play(m2, basic_play(0))];
    assert_eq!(
        group_actions_with(&view, &legal, &GroupingRules::EXACT).len(),
        1
    );
    assert_eq!(GroupingRules::default(), GroupingRules::ALL);
}

// C16h — D2 : le joueur aléatoire ne rend que des représentants.
#[test]
fn random_player_draws_among_groups() {
    let (m1, m2) = (card(March, 1), card(March, 2));
    let copies = plain_view(&[m1, m2]);
    let legal = [
        play(m1, basic_play(0)),
        play(m2, basic_play(0)),
        play(m1, CardPlay::Sideways(SidewaysEffect::Influence)),
        play(m2, CardPlay::Sideways(SidewaysEffect::Influence)),
    ];
    let mut player = RandomPlayer::new(7);
    for _ in 0..200 {
        player.request(&copies, &legal);
        let pick = player.poll().expect("réponse");
        assert!(pick == 0 || pick == 2, "{pick}");
    }

    let hand = [
        card(March, 1),
        card(Rage, 1),
        card(Stamina, 1),
        card(Determination, 1),
    ];
    let state = done(&hand_state(Hero::Tovak, &hand), sideways(hand[3]));
    let legal = legal_actions(&state, SOLO);
    let view = view(&state, SOLO);
    for _ in 0..200 {
        player.request(&view, &legal);
        let pick = player.poll().expect("réponse");
        assert!(
            !matches!(legal[pick], Action::EndTurn { .. }),
            "{:?}",
            legal[pick]
        );
    }
    let ends: Vec<Action> = legal
        .iter()
        .filter(|a| matches!(a, Action::EndTurn { .. }))
        .cloned()
        .collect();
    for _ in 0..50 {
        player.request(&view, &ends);
        let pick = player.poll().expect("réponse");
        assert_eq!(ends[pick], end(&[]));
    }
}

// --- Cas limites ---

// L1, L2 — aucune action, aucun choix ; une action, un choix.
#[test]
fn empty_and_single_decisions() {
    let view = plain_view(&[]);
    assert!(group_actions(&view, &[]).is_empty());
    let groups = group_actions(&view, &[Action::Interact]);
    assert_eq!(members(&groups), [vec![0]]);
    assert_eq!(representatives(&groups), [0]);
}

// L3 — une position hors de la Source est gardée telle quelle.
#[test]
fn unknown_die_position_kept() {
    let stamina = card(Stamina, 1);
    let view = view_with(Hero::Tovak, &[stamina], &[BLUE, BLUE]);
    let legal = [
        play(stamina, strong_play(ManaPayment::Die(8), [None; 2])),
        play(stamina, strong_play(ManaPayment::Die(9), [None; 2])),
    ];
    assert_eq!(group_actions(&view, &legal).len(), 2);
}

// Le moment du combat : de nuit, l'or est inutilisable (règle des dés posés, D5).
#[test]
fn night_prefers_gold_die() {
    let draw = card(ManaDraw, 1);
    let source = vec![RED, ManaColor::Gold, BLUE, BLUE];
    let mut view = view_with(Hero::Tovak, &[draw], &source);
    view.time_of_day = TimeOfDay::Night;
    view.combat_time_of_day = TimeOfDay::Night;
    let legal = mana_draw_legal(draw);
    let groups = group_actions(&view, &legal);
    let green = groups
        .iter()
        .map(|group| set_dice_of(&legal[group.representative])[0])
        .find(|setting| setting.color == BasicColor::Green)
        .expect("vert");
    assert_eq!(green.die, 1);
}
