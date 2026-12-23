//! Scénarios de la spec #6 (Effet maximum complet) : la cible jouée répétition par répétition, une
//! option et un coût à chaque fois (FAQ p1 et p2 ; Compendium, *Advanced Action Cards*, *Maximal
//! Effect*). MKUE p. 5, *"Composite" Effects* 1.a et 1.b.

use arcanum_core::{
    Action, AdvancedAction, BasicAction, BasicColor, BoostTarget, CardId, CardPlay, DeedCard,
    DieSetting, Effect, Element, EnemyToken, Event, GameState, ManaColor, ManaPayment,
    MaximalEffect, ModifierKind, MoveCost, Offer, Repetition, SpaceContent, Spell, Terrain, Unit,
    UnitCard, apply, legal_actions, move_cost, view,
};

mod arene;
mod decor;
use arene::*;
use decor::*;

use AdvancedAction::*;
use BasicAction::{
    BattleVersatility, Concentration, Crystallize, Determination, Improvisation, Instinct,
    ManaDraw, March, Promise, Rage, Rejuvenate, Stamina, Threaten, Tranquility,
};

// --- Aides ---

/// Effet maximum joué avec `target` : de base, ou renforcé payé par `mana`. L'option de la cible
/// se choisit à chaque répétition.
fn maximal(maximal: CardId, target: CardId, mana: Option<ManaPayment>) -> Action {
    let with = Some(BoostTarget {
        card: target,
        option: 0,
        discard: None,
        set_dice: [None, None],
    });
    let play = match mana {
        None => CardPlay::Basic {
            option: 0,
            discard: None,
            mana: None,
            with,
            gain: None,
            die: None,
        },
        Some(mana) => CardPlay::Strong {
            option: 0,
            discard: None,
            mana,
            set_dice: [None, None],
            with,
            extra_mana: None,
            gain: None,
        },
    };
    Action::PlayCard {
        card: maximal,
        play,
    }
}

/// Une répétition de base : l'option, la carte défaussée ou détruite, le mana, la carte prise et
/// le dé choisi.
fn base_play(
    option: u8,
    discard: Option<CardId>,
    mana: Option<ManaPayment>,
    gain: Option<CardId>,
    die: Option<u8>,
) -> CardPlay {
    CardPlay::Basic {
        option,
        discard,
        mana,
        with: None,
        gain,
        die,
    }
}

/// Une répétition renforcée, sans payer : l'option, la carte jouée avec Concentration, les dés
/// mis.
fn boosted_play(option: u8, with: Option<CardId>, set_dice: [Option<DieSetting>; 2]) -> CardPlay {
    CardPlay::Boosted {
        option,
        discard: None,
        set_dice,
        with: with.map(|card| BoostTarget {
            card,
            option: 0,
            discard: None,
            set_dice: [None, None],
        }),
        extra_mana: None,
        gain: None,
    }
}

fn rep(play: CardPlay) -> Action {
    Action::PlayRepetition { play, unit: None }
}

/// L'option `option` de base, sans complément.
fn base(option: u8) -> Action {
    rep(base_play(option, None, None, None, None))
}

/// L'option `option` renforcée, sans complément.
fn boosted(option: u8) -> Action {
    rep(boosted_play(option, None, [None, None]))
}

/// Les répétitions légales.
fn repetitions(state: &GameState) -> Vec<(CardPlay, Option<UnitCard>)> {
    legal_actions(state, SOLO)
        .into_iter()
        .filter_map(|action| match action {
            Action::PlayRepetition { play, unit } => Some((play, unit)),
            _ => None,
        })
        .collect()
}

/// Les cibles proposées à Effet maximum, de base (`false`) ou renforcé (`true`).
fn targets(state: &GameState, effect: CardId) -> Vec<(CardId, bool)> {
    effect_plays(state, effect)
        .into_iter()
        .filter_map(|play| match play {
            CardPlay::Basic {
                with: Some(target), ..
            } => Some((target.card, false)),
            CardPlay::Strong {
                with: Some(target), ..
            } => Some((target.card, true)),
            _ => None,
        })
        .collect()
}

fn effect() -> CardId {
    advanced(MaximalEffect)
}

fn token(color: ManaColor) -> Event {
    Event::ManaTokenGained {
        player: SOLO,
        color,
    }
}

fn in_play_area(state: &GameState, card: CardId) -> bool {
    state
        .play_area(SOLO)
        .iter()
        .any(|played| played.card == card)
}

fn guardsmen_token() -> EnemyToken {
    guardsmen()
}

fn unit(unit: Unit) -> UnitCard {
    UnitCard::new(unit, 1)
}

/// L'unité, épuisée sans effet.
fn exhausted(unit: UnitCard) -> Event {
    Event::UnitActivated {
        player: SOLO,
        unit,
        ability: 0,
        option: 0,
        effect: Effect::Nothing,
        enemy: None,
    }
}

fn activate(unit: UnitCard, option: u8) -> Action {
    Action::ActivateUnit {
        unit,
        ability: 0,
        option,
        mana: Vec::new(),
        target: None,
        enemy: None,
        leadership: false,
    }
}

// --- Options différentes ---

// Spec #6 C1 : FAQ p1 ; Compendium, *Maximal Effect* S8.
#[test]
fn maximal_effect_different_options() {
    let instinct = card(Instinct, 1);
    let state = Decor {
        hand: vec![effect(), instinct],
        ..Decor::default()
    }
    .state();
    let state = done(
        &state,
        maximal(effect(), instinct, Some(ManaPayment::Die(RED_DIE))),
    );
    let state = done(&state, boosted(0));
    let state = done(&state, boosted(1));
    assert_eq!(state.move_points(SOLO), 4);
    assert_eq!(state.influence_points(SOLO), 4);
    assert!(!owned_anywhere(&state, instinct));
    assert!(in_play_area(&state, effect()));
    assert_eq!(state.maximal_effect(SOLO), None);
}

// Spec #6 C2 : FAQ p1 ; Compendium S1, S31.
#[test]
fn maximal_effect_two_crystal_colors() {
    let crystallize = card(Crystallize, 1);
    let state = Decor {
        hand: vec![effect(), crystallize],
        ..Decor::default()
    }
    .state();
    let state = done(
        &state,
        maximal(effect(), crystallize, Some(ManaPayment::Die(RED_DIE))),
    );
    // Les options de Cristallisation renforcée : rouge, bleu, blanc, vert.
    let state = done(&state, boosted(0));
    let state = done(&state, boosted(2));
    assert_eq!(state.inventory(SOLO).crystals(BasicColor::Red), 1);
    assert_eq!(state.inventory(SOLO).crystals(BasicColor::White), 1);
}

// Spec #6 C3 : Compendium S7, S9 ; MKUE p. 6, 6.e.
#[test]
fn maximal_effect_improvisation_block_phase() {
    let improvisation = card(Improvisation, 1);
    let (march, rage, determination) = (card(March, 1), card(Rage, 1), card(Determination, 1));
    let state = Decor {
        hand: vec![effect(), improvisation, march, rage, determination],
        ..Decor::default()
    }
    .fighting();
    let state = done(&to_block_phase(&state), declare_block(prowlers()));
    let state = done(&state, maximal(effect(), improvisation, None));
    let plays = repetitions(&state);
    assert!(!plays.is_empty());
    // Les options d'Improvisation : Mouvement, Influence, Attaque, Parade.
    assert!(
        plays
            .iter()
            .all(|(play, _)| matches!(play, CardPlay::Basic { option: 3, .. })),
        "{plays:?}"
    );
    let mut state = state;
    for discarded in [march, rage, determination] {
        state = done(&state, rep(base_play(3, Some(discarded), None, None, None)));
    }
    assert_eq!(in_progress_points(&state), physical(9));
    for discarded in [march, rage, determination] {
        assert!(state.discard_pile(SOLO).contains(&discarded));
    }
}

// Spec #6 C4 : Compendium Q4, S24.
#[test]
fn maximal_effect_mixed_attack_is_one_attack() {
    let versatility = card(BattleVersatility, 1);
    let state = attacking(vec![effect(), versatility]);
    let state = done(
        &state,
        maximal(effect(), versatility, Some(ManaPayment::Die(RED_DIE))),
    );
    // Polyvalence renforcée : Attaque 4, Parade 4, Attaque de feu 3…
    let state = done(&state, boosted(2));
    let state = done(&state, boosted(0));
    let points = in_progress_points(&state);
    assert_eq!((points.physical, points.fire), (4, 3));
}

// Spec #6 C5 : carte ; Compendium S12.
#[test]
fn maximal_effect_tranquility_mixed() {
    let tranquility = card(Tranquility, 1);
    let state = Decor {
        hand: vec![effect(), tranquility, wound(1)],
        ..Decor::default()
    }
    .state();
    let deck: Vec<CardId> = state.deck(SOLO)[..2].to_vec();
    let state = done(&state, maximal(effect(), tranquility, None));
    let state = done(&state, base(0));
    let state = done(&state, base(1));
    let state = done(&state, base(1));
    // Le Soin se dépense une fois les répétitions jouées (spec 042, Q1).
    assert_eq!(state.healing_points(SOLO), 1);
    let state = done(
        &state,
        Action::SpendHealing {
            on: arcanum_core::HealingTarget::Wound,
        },
    );
    assert_eq!(wounds_in_hand(&state), 0);
    assert_eq!(state.hand(SOLO), deck);
}

// --- Coûts par répétition ---

// Spec #6 C6 : Compendium S9.
#[test]
fn maximal_effect_needs_all_discards() {
    let improvisation = card(Improvisation, 1);
    let hand = vec![effect(), improvisation, card(March, 1), card(Rage, 1)];
    let state = Decor {
        hand: hand.clone(),
        ..Decor::default()
    }
    .state();
    assert!(!targets(&state, effect()).contains(&(improvisation, false)));
    let mut more = hand;
    more.push(card(Determination, 1));
    let state = Decor {
        hand: more,
        ..Decor::default()
    }
    .state();
    assert!(targets(&state, effect()).contains(&(improvisation, false)));
}

// Spec #6 C7 : Compendium S1.
#[test]
fn maximal_effect_crystallize_three_mana() {
    let crystallize = card(Crystallize, 1);
    let decor = |tokens: usize| Decor {
        hand: vec![effect(), crystallize],
        extra: vec![token(BLUE); tokens],
        ..Decor::default()
    };
    // Un dé de la Source et un jeton : deux mana.
    let state = decor(1).state();
    assert!(!targets(&state, effect()).contains(&(crystallize, false)));
    let state = decor(2).state();
    let state = done(&state, maximal(effect(), crystallize, None));
    // Les options de Cristallisation de base : payer du rouge, du bleu, du blanc, du vert.
    let mut state = state;
    for mana in [
        ManaPayment::Die(BLUE_DIE),
        ManaPayment::Token,
        ManaPayment::Token,
    ] {
        state = done(&state, rep(base_play(1, None, Some(mana), None, None)));
    }
    assert_eq!(state.inventory(SOLO).crystals(BasicColor::Blue), 3);
}

// Spec #6 C8 : Compendium S9.
#[test]
fn maximal_effect_decompose_three() {
    let decompose = advanced(Decompose);
    let destroyed = [card(Rage, 1), card(March, 1), card(Determination, 1)];
    let mut hand = vec![effect(), decompose];
    hand.extend(destroyed);
    let state = Decor {
        hand,
        ..Decor::default()
    }
    .state();
    let mut state = done(&state, maximal(effect(), decompose, None));
    for card in destroyed {
        state = done(&state, rep(base_play(0, Some(card), None, None, None)));
    }
    let inventory = state.inventory(SOLO);
    assert_eq!(inventory.crystals(BasicColor::Red), 2);
    assert_eq!(inventory.crystals(BasicColor::Green), 2);
    assert_eq!(inventory.crystals(BasicColor::Blue), 2);
    for card in destroyed {
        assert!(!owned_anywhere(&state, card));
    }
}

// Spec #6 C9 : Compendium S32.
#[test]
fn maximal_effect_training_one_at_a_time() {
    let training = advanced(Training);
    let (rage, determination, march) = (card(Rage, 1), card(Determination, 1), card(March, 1));
    let state = Decor {
        hand: vec![effect(), training, rage, determination, march],
        advanced: vec![
            advanced(FireBolt),
            advanced(IceShield),
            advanced(PathFinding),
        ],
        ..Decor::default()
    }
    .state();
    let state = done(&state, maximal(effect(), training, None));
    let state = done(
        &state,
        rep(base_play(
            0,
            Some(rage),
            None,
            Some(advanced(FireBolt)),
            None,
        )),
    );
    // L'offre renouvelée : Éclair de glace, le premier de la pioche, y entre.
    assert!(
        state
            .offer(Offer::AdvancedActions)
            .iter()
            .any(|card| card.deed() == Some(advanced(IceBolt)))
    );
    let ice_bolt = rep(base_play(
        0,
        Some(determination),
        None,
        Some(advanced(IceBolt)),
        None,
    ));
    assert!(legal_actions(&state, SOLO).contains(&ice_bolt));
    let state = done(&state, ice_bolt);
    let state = done(
        &state,
        rep(base_play(
            0,
            Some(march),
            None,
            Some(advanced(PathFinding)),
            None,
        )),
    );
    for gained in [FireBolt, IceBolt, PathFinding] {
        assert!(state.discard_pile(SOLO).contains(&advanced(gained)));
    }
}

// Spec #6 C10 : Compendium S19, par analogie.
#[test]
fn maximal_effect_pure_magic_pays_each() {
    let pure_magic = advanced(PureMagic);
    let state = Decor {
        hand: vec![effect(), pure_magic],
        extra: vec![token(GREEN), token(WHITE), token(GREEN)],
        ..Decor::default()
    }
    .state();
    let state = done(&state, maximal(effect(), pure_magic, None));
    // Magie pure de base : vert Mouvement 4, blanc Influence 4.
    let mut state = state;
    for option in [0, 1, 0] {
        state = done(
            &state,
            rep(base_play(
                option,
                None,
                Some(ManaPayment::Token),
                None,
                None,
            )),
        );
    }
    assert_eq!(state.move_points(SOLO), 8);
    assert_eq!(state.influence_points(SOLO), 4);
    assert_eq!(state.mana_tokens(SOLO), []);
}

// Spec #6 C11 : Compendium S19.
#[test]
fn maximal_effect_magic_talent_same_spell() {
    let magic_talent = advanced(MagicTalent);
    let fireball = CardId::new(DeedCard::Spell(Spell::Fireball), 1);
    let reds = [card(Rage, 1), card(Threaten, 1), advanced(BloodRage)];
    let mut hand = vec![effect(), magic_talent];
    hand.extend(reds);
    let state = Decor {
        hand,
        spells: vec![fireball],
        extra: vec![token(RED), token(RED)],
        ..Decor::default()
    }
    .fighting();
    let state = done(&state, declare(&[prowlers()]));
    let mut state = done(&state, maximal(effect(), magic_talent, None));
    for red in reds {
        state = done(&state, rep(base_play(0, Some(red), None, None, None)));
    }
    for mana in [
        ManaPayment::Die(RED_DIE),
        ManaPayment::Token,
        ManaPayment::Token,
    ] {
        state = done(
            &state,
            Action::PlayCard {
                card: fireball,
                play: CardPlay::Cast {
                    option: 0,
                    mana,
                    black: None,
                    extra_mana: None,
                    enemy: None,
                    from_offer: true,
                    targets: Default::default(),
                },
            },
        );
    }
    assert_eq!(in_progress_points(&state).fire, 15);
    assert!(
        state
            .offer(Offer::Spells)
            .iter()
            .any(|card| card.deed() == Some(fireball))
    );
}

// --- Concentration en chaîne ---

// Spec #6 C12 : Compendium S13.
#[test]
fn maximal_effect_concentration_chain() {
    let concentration = card(Concentration, 1);
    let (march, stamina) = (card(March, 1), card(Stamina, 1));
    let state = Decor {
        hand: vec![effect(), concentration, march, stamina],
        ..Decor::default()
    }
    .state();
    let state = done(
        &state,
        maximal(effect(), concentration, Some(ManaPayment::Die(RED_DIE))),
    );
    let state = done(&state, rep(boosted_play(0, Some(march), [None, None])));
    let state = done(&state, rep(boosted_play(0, Some(stamina), [None, None])));
    assert_eq!(state.move_points(SOLO), 12);
    assert!(!owned_anywhere(&state, concentration));
    assert!(in_play_area(&state, march));
    assert!(in_play_area(&state, stamina));
}

// Spec #6 C13 : Compendium S12.
#[test]
fn maximal_effect_concentration_sees_draws() {
    let concentration = card(Concentration, 1);
    let tranquility = card(Tranquility, 1);
    // Deux cartes qui servent hors combat sur le deck.
    let drawn = vec![card(Stamina, 1), card(Promise, 1)];
    let state = Decor {
        hand: vec![effect(), concentration, tranquility, card(March, 1)],
        extra: vec![Event::DeckReshuffled {
            player: SOLO,
            order: drawn.clone(),
        }],
        ..Decor::default()
    }
    .state();
    let state = done(
        &state,
        maximal(effect(), concentration, Some(ManaPayment::Die(RED_DIE))),
    );
    // Tranquillité renforcée : Soin 2, ou piocher 2.
    let state = done(
        &state,
        rep(CardPlay::Boosted {
            option: 0,
            discard: None,
            set_dice: [None, None],
            with: Some(BoostTarget {
                card: tranquility,
                option: 1,
                discard: None,
                set_dice: [None, None],
            }),
            extra_mana: None,
            gain: None,
        }),
    );
    let boosted_cards: Vec<CardId> = repetitions(&state)
        .into_iter()
        .filter_map(|(play, _)| match play {
            CardPlay::Boosted {
                with: Some(target), ..
            } => Some(target.card),
            _ => None,
        })
        .collect();
    for card in drawn {
        assert!(
            boosted_cards.contains(&card),
            "{card:?} : {boosted_cards:?}"
        );
    }
}

// Spec #6 C14 : Compendium S9 ; Q1.
#[test]
fn maximal_effect_lost_repetition() {
    let concentration = card(Concentration, 1);
    let tranquility = card(Tranquility, 1);
    let state = Decor {
        hand: vec![effect(), concentration, tranquility],
        extra: vec![Event::DeckReshuffled {
            player: SOLO,
            order: vec![wound(1), wound(2)],
        }],
        ..Decor::default()
    }
    .state();
    let state = done(
        &state,
        maximal(effect(), concentration, Some(ManaPayment::Die(RED_DIE))),
    );
    let action = rep(CardPlay::Boosted {
        option: 0,
        discard: None,
        set_dice: [None, None],
        with: Some(BoostTarget {
            card: tranquility,
            option: 1,
            discard: None,
            set_dice: [None, None],
        }),
        extra_mana: None,
        gain: None,
    });
    let events = events_of(&state, &action);
    assert!(events.contains(&Event::RepetitionsLost {
        player: SOLO,
        count: 1,
    }));
    let state = events.iter().fold(state, apply);
    assert_eq!(state.maximal_effect(SOLO), None);
    assert!(!owned_anywhere(&state, concentration));
    assert!(
        !legal_actions(&state, SOLO)
            .iter()
            .any(|action| matches!(action, Action::PlayRepetition { .. }))
    );
}

// --- Modificateurs ---

// Spec #6 C15 : Compendium S15.
#[test]
fn maximal_effect_ambush_bonus_doubled() {
    let ambush = advanced(Ambush);
    let rage = card(Rage, 1);
    let state = Decor {
        hand: vec![effect(), ambush, rage],
        placed: vec![(prowlers(), ORCS_2)],
        ..Decor::default()
    }
    .state();
    let state = done(
        &state,
        maximal(effect(), ambush, Some(ManaPayment::Die(RED_DIE))),
    );
    let state = done(&state, boosted(0));
    let state = done(&state, boosted(0));
    assert_eq!(state.move_points(SOLO), 8);
    let state = done(&state, challenge(ORCS_2));
    let state = done(&state, Action::StartCombat);
    let state = done(&skip_to_attack_phase(&state), declare(&[prowlers()]));
    let state = done(&state, basic(rage));
    assert_eq!(in_progress_points(&state), physical(6));
}

// Spec #6 C16 : Compendium S16.
#[test]
fn ambush_then_maximal_effect_bonus_once() {
    let ambush = advanced(Ambush);
    let rage = card(Rage, 1);
    let state = Decor {
        hand: vec![ambush, effect(), rage],
        placed: vec![(prowlers(), ORCS_2)],
        ..Decor::default()
    }
    .state();
    let state = done(&state, basic(ambush));
    let state = done(&state, challenge(ORCS_2));
    let state = done(&state, Action::StartCombat);
    let state = done(&skip_to_attack_phase(&state), declare(&[prowlers()]));
    let mut state = done(&state, maximal(effect(), rage, None));
    for _ in 0..3 {
        state = done(&state, base(0));
    }
    assert_eq!(in_progress_points(&state), physical(7));
}

// Spec #6 C17 : Compendium S27.
#[test]
fn maximal_effect_into_the_heat_plus_six() {
    let into_the_heat = advanced(IntoTheHeat);
    let peasants = unit(Unit::Peasants);
    let mut extra = progress(0, 1);
    extra.extend(unit_events(&[peasants], &[]));
    let state = Decor {
        hand: vec![effect(), into_the_heat],
        extra,
        ..Decor::default()
    }
    .fighting();
    let mut state = done(&state, maximal(effect(), into_the_heat, None));
    for _ in 0..3 {
        state = done(&state, base(0));
    }
    let attack = done(&skip_to_attack_phase(&state), declare(&[prowlers()]));
    let attack = done(&attack, activate(peasants, 0));
    assert_eq!(in_progress_points(&attack), physical(8));
    let block = done(&to_block_phase(&state), declare_block(prowlers()));
    let block = done(&block, activate(peasants, 1));
    assert_eq!(in_progress_points(&block), physical(8));
}

// Spec #6 C18 : Q2.
#[test]
fn maximal_effect_intimidate_reputation_three() {
    let intimidate = advanced(Intimidate);
    let state = Decor {
        hand: vec![effect(), intimidate],
        ..Decor::default()
    }
    .state();
    let mut state = done(&state, maximal(effect(), intimidate, None));
    for _ in 0..3 {
        state = done(&state, base(0));
    }
    assert_eq!(state.influence_points(SOLO), 12);
    let state = done(&state, end_turn());
    assert_eq!(state.reputation(SOLO).value(), -3);
}

// Spec #6 C19 : Q2.
#[test]
fn maximal_effect_ice_shield_reduction_doubled() {
    let ice_shield = advanced(IceShield);
    let state = Decor {
        hand: vec![effect(), ice_shield],
        placed: vec![(guardsmen_token(), ORCS_2)],
        ..Decor::default()
    }
    .state();
    let state = done(&state, challenge(ORCS_2));
    let state = done(&state, Action::StartCombat);
    let state = done(&to_block_phase(&state), declare_block(guardsmen_token()));
    let state = done(
        &state,
        maximal(effect(), ice_shield, Some(ManaPayment::Die(RED_DIE))),
    );
    let state = done(&state, boosted(0));
    let state = done(&state, boosted(0));
    assert_eq!(in_progress_points(&state).ice, 6);
    let armor = state
        .combat(SOLO)
        .and_then(|combat| combat.enemy(guardsmen_token()))
        .map(|enemy| enemy.effective_armor());
    assert_eq!(armor, Some(1));
}

// Spec #6 C20 : une règle identique ne change rien la seconde fois.
#[test]
fn maximal_effect_same_rule_once() {
    let frost_bridge = advanced(FrostBridge);
    let state = Decor {
        hand: vec![effect(), frost_bridge],
        ..Decor::default()
    }
    .state();
    let mut state = done(&state, maximal(effect(), frost_bridge, None));
    for _ in 0..3 {
        state = done(&state, base(0));
    }
    assert_eq!(state.move_points(SOLO), 6);
    let swamp = SpaceContent {
        terrain: Terrain::Swamp,
        feature: None,
    };
    assert_eq!(
        move_cost(swamp, state.move_rules(SOLO)),
        MoveCost::Points(1)
    );
}

// Spec #6 C21 : Compendium S31.
#[test]
fn maximal_effect_diplomacy_both_elements() {
    let diplomacy = advanced(Diplomacy);
    let state = Decor {
        hand: vec![effect(), diplomacy],
        ..Decor::default()
    }
    .fighting();
    let state = to_block_phase(&state);
    let state = done(
        &state,
        maximal(effect(), diplomacy, Some(ManaPayment::Die(RED_DIE))),
    );
    let state = done(&state, boosted(0));
    let state = done(&state, boosted(1));
    assert_eq!(state.influence_points(SOLO), 8);
    let elements: Vec<Element> = state
        .modifiers(SOLO)
        .iter()
        .filter_map(|modifier| match modifier.kind {
            ModifierKind::Convert {
                to: arcanum_core::ConvertedPoints::Block { element },
                ..
            } => Some(element),
            _ => None,
        })
        .collect();
    assert!(elements.contains(&Element::Ice));
    assert!(elements.contains(&Element::Fire));
}

// Spec #6 C22 : Q3.
#[test]
fn maximal_effect_learning_twice() {
    let learning = advanced(Learning);
    let (first, second) = (card(Promise, 1), card(Promise, 2));
    let threaten = card(Threaten, 1);
    let state = Decor {
        hand: vec![effect(), learning, first, second, threaten],
        advanced: vec![advanced(FireBolt), advanced(IceBolt)],
        extra: vec![token(WHITE), token(WHITE)],
        ..Decor::default()
    }
    .state();
    let state = done(
        &state,
        maximal(effect(), learning, Some(ManaPayment::Die(RED_DIE))),
    );
    let state = done(&state, boosted(0));
    let state = done(&state, boosted(0));
    assert_eq!(state.influence_points(SOLO), 8);
    let mut state = state;
    for promise in [first, second] {
        state = done(
            &state,
            Action::PlayCard {
                card: promise,
                play: CardPlay::Strong {
                    option: 0,
                    discard: None,
                    mana: ManaPayment::Token,
                    set_dice: [None, None],
                    with: None,
                    extra_mana: None,
                    gain: None,
                },
            },
        );
    }
    let state = done(&state, basic(threaten));
    assert_eq!(state.influence_points(SOLO), 18);
    let state = done(
        &state,
        Action::LearnAdvancedAction {
            card: advanced(FireBolt),
        },
    );
    let state = done(
        &state,
        Action::LearnAdvancedAction {
            card: advanced(IceBolt),
        },
    );
    assert!(state.hand(SOLO).contains(&advanced(FireBolt)));
    assert!(state.hand(SOLO).contains(&advanced(IceBolt)));
}

// Spec #6 C23 : Compendium S20.
#[test]
fn maximal_effect_crystal_mastery_not_doubled() {
    let mastery = advanced(CrystalMastery);
    let march = card(March, 1);
    let state = Decor {
        hand: vec![effect(), mastery, march],
        extra: vec![crystal(BasicColor::Green)],
        ..Decor::default()
    }
    .state();
    let state = done(
        &state,
        maximal(effect(), mastery, Some(ManaPayment::Die(RED_DIE))),
    );
    let state = done(&state, boosted(0));
    let state = done(&state, boosted(0));
    let state = done(
        &state,
        Action::PlayCard {
            card: march,
            play: CardPlay::Strong {
                option: 0,
                discard: None,
                mana: ManaPayment::Crystal,
                set_dice: [None, None],
                with: None,
                extra_mana: None,
                gain: None,
            },
        },
    );
    assert_eq!(state.crystals_to_return(SOLO), [BasicColor::Green]);
    let state = done(&state, end_turn());
    assert_eq!(state.inventory(SOLO).crystals(BasicColor::Green), 1);
}

// --- Mana, unités ---

// Spec #6 C24 : carte.
#[test]
fn maximal_effect_blood_ritual_three() {
    let ritual = advanced(BloodRitual);
    let state = Decor {
        hand: vec![effect(), ritual],
        ..Decor::default()
    }
    .state();
    let mut state = done(&state, maximal(effect(), ritual, None));
    // Rituel de sang de base : un jeton par couleur, dans l'ordre de `ManaColor::ALL`.
    for color in [BLUE, ManaColor::Gold, ManaColor::Black] {
        let option = ManaColor::ALL
            .iter()
            .position(|&each| each == color)
            .expect("une couleur");
        state = done(&state, base(u8::try_from(option).expect("six couleurs")));
    }
    assert_eq!(wounds_in_hand(&state), 3);
    assert_eq!(state.inventory(SOLO).crystals(BasicColor::Red), 3);
    assert_eq!(
        state.mana_tokens(SOLO),
        [BLUE, ManaColor::Gold, ManaColor::Black]
    );
}

// Spec #6 C25 : Compendium S26.
#[test]
fn maximal_effect_rejuvenate_two_units() {
    let rejuvenate = card(Rejuvenate, 1);
    let (peasants, herbalists) = (unit(Unit::Peasants), unit(Unit::Herbalists));
    let mut extra = progress(0, 3);
    extra.extend(unit_events(&[peasants, herbalists], &[]));
    extra.extend([exhausted(peasants), exhausted(herbalists)]);
    let state = Decor {
        hand: vec![effect(), rejuvenate],
        extra,
        ..Decor::default()
    }
    .state();
    let state = done(&state, maximal(effect(), rejuvenate, None));
    // Rajeunissement de base : Soin 1, piocher 1, jeton vert, unité rendue disponible.
    let state = done(&state, base(2));
    let state = done(
        &state,
        Action::PlayRepetition {
            play: base_play(3, None, None, None, None),
            unit: Some(peasants),
        },
    );
    let units: Vec<Option<UnitCard>> = repetitions(&state)
        .into_iter()
        .filter(|(play, _)| matches!(play, CardPlay::Basic { option: 3, .. }))
        .map(|(_, unit)| unit)
        .collect();
    assert_eq!(units, [Some(herbalists)]);
    let state = done(
        &state,
        Action::PlayRepetition {
            play: base_play(3, None, None, None, None),
            unit: Some(herbalists),
        },
    );
    assert_eq!(state.mana_tokens(SOLO), [GREEN]);
    assert!(state.units(SOLO).iter().all(|owned| owned.ready));
}

// Spec #6 C26 : carte.
#[test]
fn maximal_effect_mana_storm_one_by_one() {
    let storm = advanced(ManaStorm);
    let state = Decor {
        hand: vec![effect(), storm],
        ..Decor::default()
    }
    .state();
    let mut state = done(&state, maximal(effect(), storm, None));
    for die in [GREEN_DIE, RED_DIE, BLUE_DIE] {
        let events = events_of(&state, &rep(base_play(0, None, None, None, Some(die))));
        assert!(events.iter().any(
            |event| matches!(event, Event::DieRerolled { die: rerolled, .. } if *rerolled == die)
        ));
        state = events.iter().fold(state, apply);
    }
    let inventory = state.inventory(SOLO);
    assert_eq!(inventory.crystals(BasicColor::Green), 1);
    assert_eq!(inventory.crystals(BasicColor::Red), 1);
    assert_eq!(inventory.crystals(BasicColor::Blue), 1);
}

// --- Déroulé, vue ---

// Spec #6 C27.
#[test]
fn maximal_effect_in_progress() {
    let instinct = card(Instinct, 1);
    let state = Decor {
        hand: vec![effect(), instinct, card(March, 1)],
        ..Decor::default()
    }
    .state();
    let state = done(
        &state,
        maximal(effect(), instinct, Some(ManaPayment::Die(RED_DIE))),
    );
    let legal = legal_actions(&state, SOLO);
    assert!(!legal.is_empty());
    assert!(
        legal
            .iter()
            .all(|action| matches!(action, Action::PlayRepetition { .. })),
        "{legal:?}"
    );
    let expected = MaximalEffect {
        card: effect(),
        target: instinct,
        strong: true,
        total: 2,
        effects: Vec::new(),
        lost: 0,
    };
    assert_eq!(view(&state, SOLO).maximal_effect, Some(expected.clone()));
    assert_eq!(expected.current(), 1);
    assert!(!state.hand(SOLO).contains(&instinct));
    let state = done(&state, boosted(0));
    let current = view(&state, SOLO)
        .maximal_effect
        .map(|maximal| maximal.current());
    assert_eq!(current, Some(2));
}

// Spec #6 C28 : spec 024.
#[test]
fn maximal_effect_undo() {
    let instinct = card(Instinct, 1);
    let events = Decor {
        hand: vec![effect(), instinct, card(March, 1)],
        ..Decor::default()
    }
    .events();
    let (mut runner, puppet) = runner(events);
    let hand = runner.state().hand(SOLO).to_vec();
    play(
        &mut runner,
        &puppet,
        maximal(effect(), instinct, Some(ManaPayment::Die(RED_DIE))),
    );
    play(&mut runner, &puppet, boosted(0));
    assert_eq!(runner.undo(), Ok(()));
    assert_eq!(runner.undo(), Ok(()));
    assert_eq!(runner.state().hand(SOLO), hand);
    assert_eq!(runner.state().maximal_effect(SOLO), None);
    assert_eq!(runner.state().move_points(SOLO), 0);
}

// Spec #6 C29 : issue privée 235.
#[test]
fn maximal_effect_play_area_line() {
    let instinct = card(Instinct, 1);
    let state = Decor {
        hand: vec![effect(), instinct],
        ..Decor::default()
    }
    .state();
    let state = done(
        &state,
        maximal(effect(), instinct, Some(ManaPayment::Die(RED_DIE))),
    );
    let state = done(&state, boosted(0));
    let state = done(&state, boosted(1));
    assert_eq!(
        view(&state, SOLO).maximal_effects,
        [MaximalEffect {
            card: effect(),
            target: instinct,
            strong: true,
            total: 2,
            effects: vec![
                Repetition {
                    boosted: None,
                    effect: Effect::Move(4),
                },
                Repetition {
                    boosted: None,
                    effect: Effect::Influence(4),
                },
            ],
            lost: 0,
        }]
    );
}

// Issue #168 : une répétition de Concentration garde la carte renforcée et l'effet qu'elle a
// donné (Marche renforcée +2 : Mouvement 6), pas le bonus de Concentration. MKUE p. 5,
// *"Composite" Effects* 1.a ; Compendium S13.
#[test]
fn maximal_effect_concentration_keeps_boosted_cards() {
    let concentration = card(Concentration, 1);
    let (march, stamina) = (card(March, 1), card(Stamina, 1));
    let state = Decor {
        hand: vec![effect(), concentration, march, stamina],
        ..Decor::default()
    }
    .state();
    let state = done(
        &state,
        maximal(effect(), concentration, Some(ManaPayment::Die(RED_DIE))),
    );
    let state = done(&state, rep(boosted_play(0, Some(march), [None, None])));
    let state = done(&state, rep(boosted_play(0, Some(stamina), [None, None])));
    let effects: Vec<Repetition> = view(&state, SOLO)
        .maximal_effects
        .into_iter()
        .flat_map(|maximal| maximal.effects)
        .collect();
    assert_eq!(
        effects,
        [
            Repetition {
                boosted: Some(march),
                effect: Effect::Move(6),
            },
            Repetition {
                boosted: Some(stamina),
                effect: Effect::Move(6),
            },
        ]
    );
}

// --- Comme aujourd'hui (spec 056) ---

// Spec #6 C30 : FAQ p1 ; Compendium S1, Q4 (spec 056 C17) : une seule Attaque, triplée.
#[test]
fn maximal_effect_triples_basic_effect() {
    let rage = card(Rage, 1);
    let state = attacking(vec![effect(), rage]);
    let mut state = done(&state, maximal(effect(), rage, None));
    for _ in 0..3 {
        state = done(&state, base(0));
    }
    assert_eq!(in_progress_points(&state), physical(6));
    assert!(!owned_anywhere(&state, rage));
    assert!(in_play_area(&state, effect()));
}

// Spec #6 C30 (spec 056 C18) : l'effet renforcé de la cible deux fois, sans la payer.
#[test]
fn strong_maximal_effect_doubles_strong_effect() {
    let march = card(March, 1);
    let state = Decor {
        hand: vec![effect(), march],
        ..Decor::default()
    }
    .state();
    let state = done(
        &state,
        maximal(effect(), march, Some(ManaPayment::Die(RED_DIE))),
    );
    let state = done(&state, boosted(0));
    let state = done(&state, boosted(0));
    assert_eq!(state.dice_taken(SOLO).len(), 1);
    assert_eq!(state.move_points(SOLO), 8);
    assert!(!owned_anywhere(&state, march));
}

// Spec #6 C30 (spec 056 C19) : FAQ p2 ; Compendium S5 : une Parade 10, un seul effet.
#[test]
fn maximal_effect_block_is_one_effect() {
    let determination = card(Determination, 1);
    let state = Decor {
        hand: vec![effect(), determination],
        ..Decor::default()
    }
    .fighting();
    let state = done(&to_block_phase(&state), declare_block(prowlers()));
    let state = done(
        &state,
        maximal(effect(), determination, Some(ManaPayment::Die(RED_DIE))),
    );
    let state = done(&state, boosted(0));
    let state = done(&state, boosted(0));
    assert_eq!(in_progress_points(&state), physical(10));
}

// Spec #6 C30 (spec 056 C20) : les gains répétés, une même option.
#[test]
fn maximal_effect_repeats_gains() {
    let concentration = card(Concentration, 1);
    let state = Decor {
        hand: vec![effect(), concentration],
        ..Decor::default()
    }
    .state();
    let mut state = done(&state, maximal(effect(), concentration, None));
    for _ in 0..3 {
        state = done(&state, base(0));
    }
    assert_eq!(state.mana_tokens(SOLO), [BLUE, BLUE, BLUE]);
}

// Spec #6 C30 (spec 056 C21) : Compendium S33, une Blessure par répétition.
#[test]
fn maximal_effect_with_blood_rage_three_wounds() {
    let blood_rage = advanced(BloodRage);
    let state = attacking(vec![effect(), blood_rage]);
    let mut state = done(&state, maximal(effect(), blood_rage, None));
    for _ in 0..3 {
        state = done(&state, base(1));
    }
    assert_eq!(in_progress_points(&state), physical(15));
    assert_eq!(wounds_in_hand(&state), 3);
}

// Spec #6 C30 (spec 056 C22) : trois cartes piochées.
#[test]
fn maximal_effect_draws_three() {
    let tranquility = card(Tranquility, 1);
    let state = Decor {
        hand: vec![effect(), tranquility],
        ..Decor::default()
    }
    .state();
    let deck: Vec<CardId> = state.deck(SOLO)[..3].to_vec();
    let mut state = done(&state, maximal(effect(), tranquility, None));
    for _ in 0..3 {
        state = done(&state, base(1));
    }
    assert_eq!(state.hand(SOLO), deck);
}

// Spec #6 C31 (spec 056 Q3) : toute carte action qui sert, Effet maximum toujours pas une cible
// de Concentration renforcée.
#[test]
fn maximal_effect_targets() {
    let (improvisation, agility, concentration, rage) = (
        card(Improvisation, 1),
        advanced(Agility),
        card(Concentration, 1),
        card(Rage, 1),
    );
    let state = Decor {
        hand: vec![effect(), improvisation, agility, concentration, rage],
        extra: vec![crystal(BasicColor::Red)],
        ..Decor::default()
    }
    .state();
    let targets = targets(&state, effect());
    for target in [
        (improvisation, false),
        (agility, false),
        (concentration, false),
        (concentration, true),
    ] {
        assert!(targets.contains(&target), "{target:?} : {targets:?}");
    }
    // Rage ne sert pas hors combat.
    assert!(targets.iter().all(|&(card, _)| card != rage), "{targets:?}");
    let state = Decor {
        hand: vec![concentration, effect(), card(March, 1)],
        ..Decor::default()
    }
    .state();
    assert!(
        effect_plays(&state, concentration)
            .iter()
            .all(|play| !matches!(
                play,
                CardPlay::Strong { with: Some(target), .. } if target.card == effect()
            ))
    );
}

// Issue #335 : deux exemplaires d'une même carte se proposent ou se refusent ensemble.
#[test]
fn maximal_effect_offers_every_copy_of_a_target() {
    let state = Decor {
        hand: vec![
            effect(),
            card(March, 1),
            card(Rage, 1),
            card(March, 2),
            card(Rage, 2),
        ],
        dice: dice(&[GREEN, BLUE, WHITE]),
        ..Decor::default()
    }
    .state();
    // Rage ne sert pas hors combat.
    assert_eq!(
        targets(&state, effect()),
        [(card(March, 1), false), (card(March, 2), false)]
    );
}

// --- Cas limites ---

// Spec #6 L1 (spec 056 L3) : renforcé, il faut un mana rouge ; la cible ne se paie jamais.
#[test]
fn strong_maximal_effect_needs_red_mana() {
    let march = card(March, 1);
    let state = Decor {
        hand: vec![effect(), march],
        dice: dice(&[GREEN, BLUE, WHITE]),
        ..Decor::default()
    }
    .state();
    refused(&state, maximal(effect(), march, Some(ManaPayment::Die(0))));
}

// Spec #6 L2 : une carte de soin n'est pas une cible en combat.
#[test]
fn maximal_effect_no_healing_in_combat() {
    let tranquility = card(Tranquility, 1);
    let rage = card(Rage, 1);
    let state = attacking(vec![effect(), tranquility, rage]);
    let targets = targets(&state, effect());
    assert!(targets.contains(&(rage, false)), "{targets:?}");
    assert!(targets.iter().all(|&(card, _)| card != tranquility));
}

// Spec #6 L3 : Compendium S32 ; Q1.
#[test]
fn maximal_effect_training_needs_known_offer() {
    let training = advanced(Training);
    let state = Decor {
        hand: vec![
            effect(),
            training,
            card(March, 1),
            card(Tranquility, 1),
            card(Rage, 1),
        ],
        advanced: vec![advanced(PathFinding), advanced(FireBolt)],
        ..Decor::default()
    }
    .state();
    assert!(!targets(&state, effect()).contains(&(training, false)));
}

// Spec #6 L4 : un complément déjà pris ne se reprend pas.
#[test]
fn repetition_cannot_reuse_a_complement() {
    let improvisation = card(Improvisation, 1);
    let march = card(March, 1);
    let state = Decor {
        hand: vec![
            effect(),
            improvisation,
            march,
            card(Rage, 1),
            card(Determination, 1),
        ],
        ..Decor::default()
    }
    .state();
    let state = done(&state, maximal(effect(), improvisation, None));
    let state = done(&state, rep(base_play(0, Some(march), None, None, None)));
    assert!(!repetitions(&state).is_empty());
    refused(&state, rep(base_play(0, Some(march), None, None, None)));
    // Pioche de mana renforcée : un dé mis par répétition, jamais le même.
    let mana_draw = card(ManaDraw, 1);
    let state = Decor {
        hand: vec![effect(), mana_draw],
        ..Decor::default()
    }
    .state();
    let state = done(
        &state,
        maximal(effect(), mana_draw, Some(ManaPayment::Die(RED_DIE))),
    );
    let set = |die| {
        [
            Some(DieSetting {
                die,
                color: BasicColor::Blue,
            }),
            None,
        ]
    };
    let state = done(&state, rep(boosted_play(0, None, set(GREEN_DIE))));
    refused(&state, rep(boosted_play(0, None, set(GREEN_DIE))));
    let state = done(&state, rep(boosted_play(0, None, set(BLUE_DIE))));
    assert_eq!(state.maximal_effect(SOLO), None);
}
