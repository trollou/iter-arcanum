//! Scénarios de la spec #194 : combat entre joueurs en Conquête éclair et totale. Tests à état
//! posé (ADR 0006) : Conquête éclair à 2, Arythea (A) puis Norowas (B), tactiques choisies ; les
//! figurines, mains et unités sont posées par des événements, jamais ce qu'un cas vérifie.

mod duel;

use arcanum_core::{
    Action, AdvancedAction, BasicAction, BasicColor, BasicEffect, CardId, CardPlay, DeedCard,
    DuelPhase, DuelStep, DuelTarget, DuelTargetView, Effect, ElementPoints, Enemy, EnemyColor,
    EnemyToken, Event, GameState, Hex, ManaColor, ManaPayment, ModifierDuration, PlayerId,
    Scenario, SidewaysEffect, Skill, Spell, Tactic, TimeOfDay, Unit, UnitCard, apply,
    legal_actions, new_game, view,
};
use duel::*;

fn can_end_turn(state: &GameState) -> bool {
    legal(state)
        .iter()
        .any(|action| matches!(action, Action::EndTurn { .. }))
}

// --- Quand on peut attaquer ---

// C1, L1 — MKUE p. 6, 6.b ; p. 12, 1.
#[test]
fn must_attack_player_on_his_space() {
    let state = a_on_b();
    assert!(legal(&state).contains(&attack_b()));
    assert!(!can_end_turn(&state));
}

// C2 — MKUE p. 7, 8.a : on traverse librement.
#[test]
fn can_move_on_from_player() {
    // La forêt voisine coûte 3 de jour.
    let forest = Hex::new(1, -1);
    let state = move_points(&a_on_b(), 3);
    let state = act(&state, Action::MoveHero { to: forest });
    assert!(can_end_turn(&state));
    assert!(!legal(&state).contains(&attack_b()));
}

// C3 — MKUE p. 7, 8.c : attaquer met fin au déplacement ; la case de départ est la case d'avant.
#[test]
fn attack_starts_duel_and_ends_movement() {
    let state = move_points(&a_on_b(), 1);
    let events = events_of(&state, &attack_b());
    assert_eq!(
        events.first(),
        Some(&Event::DuelStarted {
            aggressor: A,
            defender: B,
            hex: PLAIN,
            from: PORTAL,
        })
    );
    let state = events.iter().fold(state, apply);
    let duel = state.duel().expect("combat entre joueurs");
    assert_eq!((duel.aggressor, duel.defender), (A, B));
    assert!(!legal_actions(&state, A).iter().any(|action| matches!(
        action,
        Action::MoveHero { .. } | Action::AttackPlayer { .. }
    )));
}

// C4 — MKUE p. 18 : Première reconnaissance, pas d'attaque ; retraite forcée.
#[test]
fn no_attack_in_first_reconnaissance() {
    assert!(!Scenario::first_reconnaissance().player_combat());
    assert!(Scenario::blitz_conquest().player_combat());
    assert!(Scenario::full_conquest().player_combat());
}

// L2 — MKUE p. 12, 1.b et 1.c : après l'annonce de la fin de la manche, pas d'attaque.
#[test]
fn no_attack_after_end_of_round_announced() {
    let state = start(Scenario::blitz_conquest());
    let state = placed(&state, B, PLAIN);
    let state = apply(state, &Event::EndOfRoundAnnounced { player: B });
    let state = move_points(&state, 2);
    let state = act(&state, Action::MoveHero { to: PLAIN });
    assert!(!legal(&state).contains(&attack_b()));
    assert!(can_end_turn(&state));
}

// L4 — spec #191 : sur le portail, plusieurs figurines, pas d'attaque.
#[test]
fn no_attack_on_portal() {
    let state = start(Scenario::blitz_conquest());
    assert_eq!(state.figure(B), Some(PORTAL));
    assert!(!legal(&state).contains(&attack_b()));
}

// C5 — MKUE p. 8, 1.a ; p. 7, 8.b : la forteresse de l'autre, présent.
#[test]
fn entering_present_owners_keep_attacks_him() {
    let state = move_points(&keep_of_b(), 3);
    let reputation = state.reputation(A).value();
    let state = act(&state, Action::MoveHero { to: KEEP });
    assert_eq!(state.figure(A), Some(KEEP));
    assert_eq!(state.reputation(A).value(), reputation - 1);
    assert!(legal(&state).contains(&attack_b()));
    assert!(!can_end_turn(&state));
    assert!(
        !legal(&state)
            .iter()
            .any(|action| matches!(action, Action::MoveHero { .. }))
    );
}

/// État posé : `player` sans carte en main, ni dans son deck, ni dans sa zone de jeu.
fn without_cards(state: GameState, player: PlayerId) -> GameState {
    let cards: Vec<CardId> = state.play_area(player).iter().map(|p| p.card).collect();
    // Reprendre des cartes jouées (Distorsion temporelle) donne aussi un tour supplémentaire.
    let state = if cards.is_empty() {
        state
    } else {
        apply(state, &Event::CardsReturnedToHand { player, cards })
    };
    let drawn = state.deck(player).to_vec();
    let held: Vec<CardId> = state.hand(player).iter().chain(&drawn).copied().collect();
    let drawn = drawn
        .into_iter()
        .map(|card| Event::CardDrawn { player, card });
    let discarded = held
        .into_iter()
        .map(|card| Event::CardDiscarded { player, card });
    let state = drawn
        .chain(discarded)
        .fold(state, |state, event| apply(state, &event));
    assert!(state.deck(player).is_empty() && state.hand(player).is_empty());
    assert!(state.play_area(player).is_empty());
    state
}

/// A, des Paysans avec lui, sans carte ou non, à côté de B posé sur `hex`.
fn beside_b(state: &GameState, hex: Hex, cards: bool) -> GameState {
    let state = recruited(&placed(state, B, hex), A, UnitCard::new(Unit::Peasants, 1));
    if cards {
        state
    } else {
        without_cards(state, A)
    }
}

// L15, issue #533 — MKUE p. 6, 3.b et 4 : sans carte au début du tour, annoncer et rien d'autre, donc
// pas de Déplacement des Paysans pour attaquer B.
#[test]
fn no_attack_when_end_of_round_must_be_announced() {
    let start = start(Scenario::blitz_conquest());
    let state = beside_b(&start, PLAIN, false);
    assert_eq!(legal(&state), [Action::AnnounceEndOfRound]);
    assert!(peasants_walk(&beside_b(&start, PLAIN, true)).is_some());
    let state = act(&state, Action::AnnounceEndOfRound);
    assert_eq!(picker(&state), B);
}

// L15, issue #533 — MKUE p. 6, 3.b ; p. 7, 8.b : ni pour entrer chez l'autre, présent, ni sur sa case.
#[test]
fn no_entry_into_present_owners_keep_when_end_of_round_must_be_announced() {
    // A a fini son tour d'avant devant la forteresse.
    let state = apply(keep_of_b(), &Event::TurnEnded { player: A });
    assert_eq!(
        legal(&beside_b(&state, KEEP, false)),
        [Action::AnnounceEndOfRound]
    );
    assert!(peasants_walk(&beside_b(&state, KEEP, true)).is_some());
}

/// L'activation des Paysans qui donne Déplacement 2.
fn peasants_walk(state: &GameState) -> Option<Action> {
    legal(state)
        .into_iter()
        .filter(|action| matches!(action, Action::ActivateUnit { .. }))
        .find(|action| act(state, action.clone()).move_points(A) == 2)
}

// L17, issue #533 — MKUE p. 6, 3 et 6.b : arrivé chez un autre héros par une unité ou une compétence, sans
// carte jouée, on l'attaque ou on subit la retraite forcée ; l'annonce laisserait deux figurines sur la même case.
#[test]
fn no_announcement_from_another_heros_space() {
    let state = placed(&start(Scenario::blitz_conquest()), B, PLAIN);
    // Deck vide, des cartes en main, et des Paysans pour le déplacement.
    let state = state
        .deck(A)
        .to_vec()
        .into_iter()
        .fold(state, |state, card| {
            apply(state, &Event::CardDrawn { player: A, card })
        });
    let state = recruited(&state, A, UnitCard::new(Unit::Peasants, 1));
    let announces = |state: &GameState| legal(state).contains(&Action::AnnounceEndOfRound);
    assert!(announces(&state));
    let walk = peasants_walk(&state).expect("Déplacement 2 des Paysans");
    let state = act(&act(&state, walk), Action::MoveHero { to: PLAIN });
    assert!(!announces(&state) && legal(&state).contains(&attack_b()));
    // Jeton de B retourné : pas d'attaque, mais la fin du tour, avec sa retraite.
    let flipped = apply(state, &Event::RoundOrderTokenFlipped { player: B });
    assert!(!announces(&flipped) && can_end_turn(&flipped));
}

/// État posé : A sur la case de B, une Bannière de protection pour seule carte et des Paysans ; A
/// assigne la bannière.
fn last_card_assigned(state: GameState) -> GameState {
    let peasants = UnitCard::new(Unit::Peasants, 1);
    let state = recruited(&without_cards(state, A), A, peasants);
    let state = apply(
        state,
        &Event::CardDrawn {
            player: A,
            card: banner(),
        },
    );
    let state = act(
        &state,
        Action::AssignBanner {
            card: banner(),
            unit: peasants,
        },
    );
    assert!(state.hand(A).is_empty() && state.play_area(A).is_empty());
    state
}

// L15, issue #504 — MKUE p. 6, 3 et 6.b : le tour commencé avec une carte, assignée depuis, se joue :
// l'attaque reste permise.
#[test]
fn last_card_assigned_still_attacks() {
    let state = placed(&start(Scenario::blitz_conquest()), B, PLAIN);
    let state = last_card_assigned(placed(&state, A, PLAIN));
    assert!(legal(&state).contains(&attack_b()));
}

// L16, issue #504 — MKUE p. 6, 3 : de même, sans combat possible, on finit son tour.
#[test]
fn last_card_assigned_still_ends_turn() {
    let state = start(Scenario::blitz_conquest());
    let state = last_card_assigned(placed(&state, A, PLAIN));
    assert!(can_end_turn(&state));
}

// Issue #504 — MKUE p. 6, 3.d : la bannière assignée au tour d'avant ne compte plus ; B annonce, A
// n'a plus rien, son dernier tour est passé.
#[test]
fn card_assigned_last_turn_does_not_save_the_final_turn() {
    let state = start(Scenario::blitz_conquest());
    let state = last_card_assigned(placed(&state, A, PLAIN));
    let state = without_cards(act(&state, end_turn(&state)), B);
    assert_eq!(picker(&state), B);
    let events = events_of(&state, &Action::AnnounceEndOfRound);
    assert!(events.contains(&Event::TurnForfeited { player: A }));
}

// L16, issue #504 — MKUE p. 6, 3 : la dernière Blessure soignée pendant le tour, on le finit.
#[test]
fn last_wound_healed_still_ends_turn() {
    let wound = CardId::new(DeedCard::Wound, 1);
    let state = without_cards(start(Scenario::blitz_conquest()), A);
    let events = [
        Event::CardDrawn {
            player: A,
            card: wound,
        },
        Event::WoundsHealed {
            player: A,
            wounds: vec![wound],
        },
    ];
    let state = events.iter().fold(state, apply);
    assert!(state.hand(A).is_empty());
    assert!(can_end_turn(&state));
}

// L16, issue #504 — spec 040, L3 : plus d'annonce après l'interaction, on finit son tour.
#[test]
fn out_of_cards_during_interaction_still_ends_turn() {
    let state = placed(&keep_of_b(), A, VILLAGE);
    let state = without_cards(act(&state, Action::Interact), A);
    assert!(can_end_turn(&state));
    assert!(!legal(&state).contains(&Action::AnnounceEndOfRound));
}

// L16, issue #504 — MKUE p. 12, 3 : la dernière carte partie (Blessure soignée, bannière) après
// l'attaque, l'annonce n'est plus permise ; chacun finit son tour.
#[test]
fn out_of_cards_after_duel_still_ends_turn() {
    let state = duel_on(PLAIN, true);
    let state = draw(state.clone()).iter().fold(state, apply);
    let state = without_cards(state, B);
    assert_eq!(picker(&state), B);
    assert!(!legal(&state).contains(&Action::AnnounceEndOfRound));
    let state = act(&state, end_turn(&state));
    assert_eq!(picker(&state), A);
    let state = without_cards(state, A);
    assert!(!legal(&state).contains(&Action::AnnounceEndOfRound));
    // Le tour de B est passé (défense complète) ; A doit alors annoncer.
    let state = act(&state, end_turn(&state));
    assert_eq!(picker(&state), A);
    assert!(legal(&state).contains(&Action::AnnounceEndOfRound));
}

// L16, issue #504 — MKUE p. 6, 3 : dans le dernier tour de la manche déjà annoncée, la dernière
// Blessure soignée n'empêche pas de finir le tour.
#[test]
fn out_of_cards_in_last_turn_of_round_still_ends_turn() {
    let state = start(Scenario::blitz_conquest());
    let state = apply(state, &Event::EndOfRoundAnnounced { player: B });
    let state = without_cards(state, A);
    assert!(can_end_turn(&state));
}

// --- Défense ---

fn gained(state: &GameState, player: PlayerId, skill: Skill) -> GameState {
    apply(state.clone(), &Event::SkillGained { player, skill })
}

fn uses_skill(state: &GameState, skill: Skill) -> bool {
    legal(state)
        .iter()
        .any(|action| matches!(action, Action::UseSkill { skill: used, .. } if *used == skill))
}

// C6, L6 — MKUE p. 12, 3 : les effets « avant votre tour », puis le choix.
#[test]
fn defender_may_plunder_before_choosing() {
    let state = attacked_on(VILLAGE);
    assert_eq!(picker(&state), B);
    let legal_now = legal(&state);
    assert!(legal_now.contains(&Action::PlunderVillage));
    assert!(legal_now.contains(&attend(true)));
    assert!(legal_now.contains(&attend(false)));
    let state = act(&state, Action::PlunderVillage);
    assert_eq!(picker(&state), B);
    assert!(legal(&state).contains(&attend(true)));
    let state = act(&state, attend(false));
    assert!(!legal_actions(&state, B).contains(&Action::PlunderVillage));
}

// C6, issue #540 — MKUE p. 12, 3 ; Compendium, *Turn Start* S1 : entre deux tours, ce que le défenseur a
// fait à son tour précédent (Blessure soignée, Appel du mana) ne l'empêche pas de piller.
#[test]
fn defender_may_plunder_whatever_his_previous_turn() {
    let wounds = vec![CardId::new(DeedCard::Wound, 1)];
    let healed = vec![
        Event::WoundsTaken {
            player: B,
            enemy: EnemyToken::new(Enemy::Prowlers, 1),
            wounds: wounds.clone(),
        },
        Event::WoundsHealed { player: B, wounds },
    ];
    let searched = vec![
        Event::TacticChosen {
            player: B,
            tactic: Tactic::ManaSearch,
        },
        Event::ManaSearchUsed { player: B },
    ];
    for events in [healed, searched] {
        let state = events.iter().fold(keep_of_b(), apply);
        let state = attacked_on_from(state, VILLAGE);
        assert!(
            legal(&state).contains(&Action::PlunderVillage),
            "{events:?}"
        );
    }
}

// C6, issue #533 : sans carte en main ni dans le deck, le défenseur ne pille pas, il n'y a rien à piocher.
#[test]
fn defender_without_cards_does_not_plunder() {
    let legal_now = legal(&without_cards(attacked_on(VILLAGE), B));
    assert_eq!(legal_now, [attend(false)]);
}

// C7 — MKUE p. 12, 3.a : défense complète.
#[test]
fn full_defense_flips_token_and_allows_die_and_skills() {
    let state = gained(&attacked_on(PLAIN), B, Skill::DaySharpshooting);
    let events = events_of(&state, &attend(true));
    assert!(events.contains(&Event::RoundOrderTokenFlipped { player: B }));
    let state = events.iter().fold(state, apply);
    assert!(state.round_order_flipped(B));
    assert_eq!(picker(&state), B);
    assert!(!state.source_dice_forbidden(B));
    assert!(uses_skill(&state, Skill::DaySharpshooting));
}

// C8 — MKUE p. 12, 3.a : les effets du début du tour.
#[test]
fn full_defense_gets_glade_token() {
    let state = attacked_on(GLADE);
    let events = events_of(&state, &attend(true));
    assert!(events.contains(&Event::ManaTokenGained {
        player: B,
        color: ManaColor::Gold,
    }));
    let events = events_of(&state, &attend(false));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::ManaTokenGained { .. }))
    );
}

// C9, L8 — MKUE p. 12, 3.b ; Compendium, *PvP* S3 : défense partielle.
#[test]
fn partial_defense_forbids_die_and_skills_but_motivation() {
    let state = gained(&attacked_on(PLAIN), B, Skill::DaySharpshooting);
    let state = gained(&state, B, Skill::MotivationNorowas);
    let state = act(&state, attend(false));
    assert!(!state.round_order_flipped(B));
    assert_eq!(picker(&state), B);
    assert!(state.source_dice_forbidden(B));
    assert!(!uses_skill(&state, Skill::DaySharpshooting));
    assert!(uses_skill(&state, Skill::MotivationNorowas));
}

// C10 — MKUE p. 12, 3 ; FAQ p2 : pas d'annonce de fin de manche pendant le combat.
#[test]
fn defender_cannot_announce_end_of_round() {
    let state = attacked_on(PLAIN);
    let deck = state.deck(B).to_vec();
    let state = deck.into_iter().fold(state, |state, card| {
        apply(state, &Event::CardDrawn { player: B, card })
    });
    assert!(!legal(&state).contains(&Action::AnnounceEndOfRound));
    let state = act(&state, attend(false));
    assert_eq!(picker(&state), B);
    assert!(!legal(&state).contains(&Action::AnnounceEndOfRound));
}

// L7 — MKUE p. 12, note de 3.a : une main de Blessures seulement.
#[test]
fn full_defense_refused_with_only_wounds() {
    let state = attacked_on(PLAIN);
    let hand = state.hand(B).to_vec();
    let state = hand.into_iter().fold(state, |state, card| {
        apply(state, &Event::CardDiscarded { player: B, card })
    });
    let state = apply(
        state,
        &Event::WoundsTaken {
            player: B,
            enemy: EnemyToken::new(Enemy::Prowlers, 1),
            wounds: vec![CardId::new(DeedCard::Wound, 1)],
        },
    );
    assert!(!legal(&state).contains(&attend(true)));
    assert!(legal(&state).contains(&attend(false)));
}

// --- Phase à distance ---

fn block_declared(events: &[Event]) -> Option<(u32, u32, u32)> {
    events.iter().find_map(|event| match *event {
        Event::DuelBlockDeclared {
            total,
            reduction,
            damage,
            ..
        } => Some((total, reduction, damage)),
        _ => None,
    })
}

// C11 — MKUE p. 12, 4.c : à distance, la parade compte à moitié.
#[test]
fn ranged_block_counts_half() {
    let state = b_ranged_three();
    assert_eq!(picker(&state), A);
    let (state, determination) = given(&state, A, BasicAction::Determination);
    let state = played(&state, determination, false, 1);
    let events = events_of(&state, &Action::DeclareDuelBlock);
    assert_eq!(block_declared(&events), Some((2, 1, 2)));
}

fn sideways_play(state: &GameState) -> bool {
    legal(state).iter().any(|action| {
        matches!(
            action,
            Action::PlayCard {
                play: CardPlay::Sideways(_),
                ..
            }
        )
    })
}

// C13, L11 — MKUE p. 12, 3.b : ni carte de côté ni attaque de mêlée à distance.
#[test]
fn no_sideways_nor_melee_in_ranged_phase() {
    let state = duel_on(PLAIN, true);
    assert_eq!(picker(&state), B);
    assert!(legal_actions(&state, A).is_empty());
    let (state, rage) = given(&state, B, BasicAction::Rage);
    assert!(!sideways_play(&state));
    assert_eq!(play_card(&state, rage, false, 0), None);
    let state = b_ranged_three();
    assert!(!sideways_play(&state));
}

// C14 — MKUE p. 12, note de 4.c : la parade « double contre Vif » compte en entier à distance.
#[test]
fn swift_block_counts_fully_at_range() {
    let guardsmen = UnitCard::new(Unit::UtemGuardsmen, 1);
    let state = recruited(&b_ranged_three(), A, guardsmen);
    let activate = legal(&state)
        .into_iter()
        .find(|action| {
            matches!(action, Action::ActivateUnit { unit, ability: 1, .. } if *unit == guardsmen)
        })
        .expect("Parade des Gardes d'Utem");
    let state = act(&state, activate);
    let events = events_of(&state, &Action::DeclareDuelBlock);
    assert_eq!(block_declared(&events), Some((4, 4, 0)));
}

// C15 — MKUE p. 12, 3.a : contre le défenseur fortifié, le siège seul.
#[test]
fn fortified_defender_only_siege_from_aggressor() {
    let state = token(&duel_on(KEEP, true), B, BasicColor::White);
    let (state, swiftness) = given(&state, B, BasicAction::Swiftness);
    assert!(play_card(&state, swiftness, true, 0).is_some());
    let state = act(&state, Action::PassDuelAttack);
    assert_eq!(picker(&state), A);
    let state = token(&state, A, BasicColor::Red);
    let (state, versatility) = given(&state, A, BasicAction::BattleVersatility);
    assert_eq!(play_card(&state, versatility, true, 4), None);
    assert!(play_card(&state, versatility, true, 5).is_some());
}

// Issue #230 — MKUE p. 13, *Special Combat Effects* 3 : une Démolition (ignore les fortifications
// du site ; les ennemis perdent 1 d'Armure) jouée en cours d'échange lève le siège seul.
#[test]
fn demolish_played_mid_exchange_lifts_siege_only() {
    let state = act(&duel_on(KEEP, true), Action::PassDuelAttack);
    // Un jeton rouge pour la Démolition, un autre pour renforcer la carte de combat.
    let state = token(&token(&state, A, BasicColor::Red), A, BasicColor::Red);
    let (state, versatility) = given(&state, A, BasicAction::BattleVersatility);
    assert!(view(&state, A).duel.is_some_and(|duel| duel.siege_only));
    assert_eq!(play_card(&state, versatility, true, 4), None);
    let demolish = CardId::new(DeedCard::Spell(Spell::Demolish), 1);
    let state = apply(
        state,
        &Event::CardDrawn {
            player: A,
            card: demolish,
        },
    );
    let cast = Action::PlayCard {
        card: demolish,
        play: CardPlay::Cast {
            option: 0,
            mana: ManaPayment::Token,
            black: None,
            extra_mana: None,
            enemy: None,
            from_offer: false,
            targets: Default::default(),
        },
    };
    let state = act(&state, cast);
    assert!(view(&state, A).duel.is_some_and(|duel| !duel.siege_only));
    assert!(play_card(&state, versatility, true, 4).is_some());
}

// C16 — MKUE p. 12, 6 ; p. 13, 1.a : deux passes, la mêlée, l'agresseur le premier.
#[test]
fn two_passes_end_ranged_phase() {
    let state = act(&duel_on(PLAIN, true), Action::PassDuelAttack);
    assert_eq!(picker(&state), A);
    let events = events_of(&state, &Action::PassDuelAttack);
    assert!(events.contains(&Event::DuelPhaseEnded));
    let state = events.iter().fold(state, apply);
    assert_eq!(picker(&state), A);
    let duel = state.duel().expect("combat entre joueurs");
    assert_eq!((duel.phase, duel.attacker), (DuelPhase::Melee, A));
}

// L12 — valider une attaque à 0, passer avec une attaque en cours : refusés.
#[test]
fn declare_needs_points_and_pass_none() {
    let state = duel_on(PLAIN, true);
    refused(&state, Action::DeclareDuelAttack);
    let state = token(&state, B, BasicColor::White);
    let (state, swiftness) = given(&state, B, BasicAction::Swiftness);
    let state = played(&state, swiftness, true, 0);
    refused(&state, Action::PassDuelAttack);
}

// --- Dégâts ---

fn wounds_in_hand(state: &GameState, player: PlayerId) -> usize {
    state
        .hand(player)
        .iter()
        .filter(|card| card.card().is_wound())
        .count()
}

// C12 — MKUE p. 12, 5.b : autant que l'armure, une Blessure.
#[test]
fn damage_equal_to_armor_wounds_hero() {
    let state = b_hits_a(true);
    assert_eq!(picker(&state), B);
    let before = wounds_in_hand(&state, A);
    assert!(legal(&state).contains(&assign(DuelTarget::Hero)));
    let state = act(&state, assign(DuelTarget::Hero));
    assert_eq!(wounds_in_hand(&state, A), before + 1);
    // Plus de dégâts : l'échange suivant, A attaque.
    assert_eq!(picker(&state), A);
}

// C20, L14 — MKUE p. 12, 5.a : unité résistante, armure doublée ; blessée, plus une cible.
#[test]
fn resistant_unit_needs_double_armor() {
    let golems = UnitCard::new(Unit::GuardianGolems, 1);
    let state = recruited(&duel_on(PLAIN, true), B, golems);
    let state = a_melee_eight(state);
    assert_eq!(picker(&state), A);
    let events = events_of(&state, &assign(DuelTarget::Unit(golems)));
    assert!(events.contains(&Event::DuelDamageAssigned {
        target: DuelTarget::Unit(golems),
        cost: 6,
    }));
    assert!(events.contains(&Event::UnitWounded {
        player: B,
        unit: golems,
        wounds: 1,
    }));
    let state = events.iter().fold(state, apply);
    assert_eq!(state.duel().map(|duel| duel.damage), Some(2));
    assert!(!legal(&state).contains(&assign(DuelTarget::Unit(golems))));
    assert!(legal(&state).contains(&assign(DuelTarget::Hero)));
}

// C21 — MKUE p. 12, 5.b : le héros, autant de fois que voulu.
#[test]
fn hero_can_be_wounded_several_times() {
    let mut state = a_melee_eight(duel_on(PLAIN, true));
    let before = wounds_in_hand(&state, B);
    for _ in 0..3 {
        state = act(&state, assign(DuelTarget::Hero));
    }
    assert_eq!(wounds_in_hand(&state, B), before + 3);
}

// C22 — MKUE p. 12, 5.b ; spec 034 : assommé par les Blessures de tout le combat.
#[test]
fn knocked_out_in_duel() {
    let state = a_melee_eight(duel_on(PLAIN, true));
    // État posé : B (niveau 1, limite de main 5) a déjà reçu une Blessure dans ce combat.
    let mut state = apply(
        state,
        &Event::DuelWoundsTaken {
            player: B,
            wounds: vec![CardId::new(DeedCard::Wound, 90)],
        },
    );
    for _ in 0..3 {
        let events = events_of(&state, &assign(DuelTarget::Hero));
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, Event::KnockedOut { .. }))
        );
        state = events.iter().fold(state, apply);
    }
    let events = events_of(&state, &assign(DuelTarget::Hero));
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::KnockedOut { player, .. } if *player == B))
    );
    let state = events.iter().fold(state, apply);
    assert!(state.hand(B).iter().all(|card| card.card().is_wound()));
}

// C25 — MKUE p. 12, 5.c : les dégâts qu'on ne peut pas assigner sont perdus.
#[test]
fn unassigned_damage_is_lost() {
    let state = b_hits_a(false);
    let state = act(&state, assign(DuelTarget::Hero));
    assert_eq!(state.duel().map(|duel| duel.damage), Some(1));
    assert_eq!(picker(&state), B);
    assert_eq!(legal(&state), vec![Action::EndDuelDamage]);
    let events = events_of(&state, &Action::EndDuelDamage);
    assert_eq!(events, vec![Event::DuelDamageEnded { lost: 1 }]);
}

// --- Phase de mêlée ---

fn sideways_attack(state: &GameState) -> GameState {
    let sideways = legal(state)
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
    act(state, sideways)
}

// C17 — MKUE p. 13, 1.c : de côté, Attaque physique 1.
#[test]
fn sideways_adds_physical_one_in_melee() {
    let state = sideways_attack(&melee(duel_on(PLAIN, true)));
    let events = events_of(&state, &Action::DeclareDuelAttack);
    assert_eq!(
        events.first(),
        Some(&Event::DuelAttackDeclared {
            attacker: A,
            points: physical(1),
        })
    );
}

/// En mêlée, A attaque B de Polyvalence renforcée (Attaque de feu 3), payée d'un jeton rouge.
fn a_fire_three(state: GameState) -> GameState {
    let state = token(&melee(state), A, BasicColor::Red);
    let (state, versatility) = given(&state, A, BasicAction::BattleVersatility);
    let state = played(&state, versatility, true, 2);
    act(&state, Action::DeclareDuelAttack)
}

// C18 — MKUE p. 13, 1.d ; p. 12, 4.a : en mêlée, la parade compte en entier, l'efficacité aussi.
#[test]
fn melee_block_counts_fully() {
    let golems = UnitCard::new(Unit::GuardianGolems, 1);
    let state = recruited(&duel_on(PLAIN, true), B, golems);
    let state = a_fire_three(token(&state, B, BasicColor::Blue));
    assert_eq!(picker(&state), B);
    let ice = legal(&state)
        .into_iter()
        .find(|action| {
            matches!(action, Action::ActivateUnit { unit, ability: 2, .. } if *unit == golems)
        })
        .expect("Parade de glace 4 des Golems");
    let events = events_of(&act(&state, ice), &Action::DeclareDuelBlock);
    assert_eq!(block_declared(&events), Some((4, 4, 0)));
    // Rage et Détermination de base : Parade physique 4, inefficace contre le feu.
    let (state, rage) = given(&state, B, BasicAction::Rage);
    let (state, determination) = given(&state, B, BasicAction::Determination);
    let state = played(&played(&state, rage, false, 1), determination, false, 1);
    let events = events_of(&state, &Action::DeclareDuelBlock);
    assert_eq!(block_declared(&events), Some((2, 2, 1)));
}

// C19 — MKUE p. 12, 4.a ; Compendium, *PvP* S11 : efficace contre un des éléments suffit.
#[test]
fn block_efficient_against_one_element() {
    use arcanum_core::{Efficiency, Element, duel_block_efficiency};
    let attack = ElementPoints {
        fire: 3,
        physical: 2,
        ..ElementPoints::default()
    };
    assert_eq!(
        duel_block_efficiency(&attack, Element::Ice),
        Efficiency::Full
    );
    assert_eq!(
        duel_block_efficiency(&attack, Element::Fire),
        Efficiency::Full
    );
    let fire = ElementPoints {
        fire: 3,
        ..ElementPoints::default()
    };
    assert_eq!(
        duel_block_efficiency(&fire, Element::Fire),
        Efficiency::Halved
    );
}

// C23 — MKUE p. 13, 2.a : voler un artefact pour 5.
#[test]
fn steal_artifact_for_five() {
    let (peasants, state) = b_with_artifacts();
    assert_eq!(state.duel().map(|duel| duel.damage), Some(9));
    // La bannière d'une unité non blessée ne se vole pas.
    assert!(!legal(&state).contains(&assign(DuelTarget::Artifact(banner()))));
    let events = events_of(&state, &assign(DuelTarget::Artifact(ruby_ring())));
    assert!(events.contains(&Event::DuelDamageAssigned {
        target: DuelTarget::Artifact(ruby_ring()),
        cost: 5,
    }));
    assert!(events.contains(&Event::ArtifactStolen {
        from: B,
        to: A,
        card: ruby_ring(),
    }));
    let stolen = events.iter().fold(state.clone(), apply);
    assert!(stolen.discard_pile(A).contains(&ruby_ring()));
    assert!(!stolen.discard_pile(B).contains(&ruby_ring()));
    // Les Paysans blessés par cette attaque (4) : leur bannière se vole (5).
    let state = act(&state, assign(DuelTarget::Unit(peasants)));
    let events = events_of(&state, &assign(DuelTarget::Artifact(banner())));
    assert!(events.contains(&Event::ArtifactStolen {
        from: B,
        to: A,
        card: banner(),
    }));
    let state = events.iter().fold(state, apply);
    assert!(state.discard_pile(A).contains(&banner()));
}

// C24, L13 — MKUE p. 13, 2.b : repousser, le coût du terrain sans modificateur.
#[test]
fn push_back_costs_unmodified_move() {
    let state = a_melee_eight(duel_on(PLAIN, true));
    let forest = Hex::new(1, -1);
    let legal_now = legal(&state);
    assert!(legal_now.contains(&assign(DuelTarget::PushBack(forest))));
    assert!(legal_now.contains(&assign(DuelTarget::PushBack(PORTAL))));
    // Forteresse non conquise, mer : pas de repousser.
    assert!(!legal_now.contains(&assign(DuelTarget::PushBack(Hex::new(2, -1)))));
    assert!(!legal_now.contains(&assign(DuelTarget::PushBack(Hex::new(0, 1)))));
    let events = events_of(&state, &assign(DuelTarget::PushBack(forest)));
    assert!(events.contains(&Event::DuelDamageAssigned {
        target: DuelTarget::PushBack(forest),
        cost: 3,
    }));
    assert!(events.contains(&Event::PlayerPushedBack {
        player: B,
        to: forest,
    }));
    assert!(events.contains(&Event::DuelEnded { winner: Some(A) }));
    let state = events.iter().fold(state, apply);
    assert_eq!(state.figure(B), Some(forest));
    // À distance, ni vol ni repousser.
    let state = b_hits_a(false);
    assert!(!legal(&state).iter().any(|action| matches!(
        action,
        Action::AssignDuelDamage {
            target: DuelTarget::Artifact(_) | DuelTarget::PushBack(_)
        }
    )));
}

// Issue #230 — MKUE p. 13, 2.b : de nuit, repousser sur une forêt coûte 5 (3 de jour).
#[test]
fn push_back_forest_costs_five_at_night() {
    let night = Event::RoundStarted {
        round: 2,
        time_of_day: TimeOfDay::Night,
    };
    // La manche de nuit, avant tout choix de tactique.
    let config = config(Scenario::blitz_conquest());
    let events = new_game(&config, &mut config.rngs());
    let new = events.iter().fold(GameState::default(), apply);
    let mut started = apply(new, &night);
    // A prend la première tactique de nuit offerte, B la dernière : A joue avant B.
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
    let state = a_melee_eight(act(
        &attacked_on_from(keep_of_b_from(started), PLAIN),
        attend(true),
    ));
    let forest = Hex::new(1, -1);
    let events = events_of(&state, &assign(DuelTarget::PushBack(forest)));
    assert!(events.contains(&Event::DuelDamageAssigned {
        target: DuelTarget::PushBack(forest),
        cost: 5,
    }));
}

// --- Issue et après ---

fn fame_gained(events: &[Event], player: PlayerId) -> u32 {
    events
        .iter()
        .filter_map(|event| match *event {
            Event::FameGained { player: p, fame } if p == player => Some(fame),
            _ => None,
        })
        .sum()
}

/// A repousse B dans sa case d'origine (le portail).
fn push_b(state: &GameState) -> Vec<Event> {
    events_of(state, &assign(DuelTarget::PushBack(PORTAL)))
}

// C26 — MKUE p. 13, *Combat Outcome* 1.a à 1.c.
#[test]
fn winner_fame_by_level_and_fame() {
    let state = progressed(&duel_on(PLAIN, true), B, 10, 3);
    assert_eq!((state.level(A), state.level(B)), (1, 3));
    assert_eq!(fame_gained(&push_b(&a_melee_eight(state)), A), 5);
    let state = progressed(&duel_on(PLAIN, true), B, 2, 1);
    assert_eq!(fame_gained(&push_b(&a_melee_eight(state)), A), 1);
    let state = progressed(&duel_on(PLAIN, true), A, 2, 1);
    assert_eq!(fame_gained(&push_b(&a_melee_eight(state)), A), 0);
}

// Spec #252, C15 — MKUE p. 13, *Combat Outcome* 1 : la vue donne la Gloire de la victoire avant
// le repousser, à l'assignation seulement.
#[test]
fn view_shows_win_fame() {
    let win_fame = |state: &GameState| view(state, A).duel.expect("combat").win_fame;
    let state = a_melee_eight(progressed(&duel_on(PLAIN, true), B, 10, 3));
    assert_eq!(win_fame(&state), 5);
    assert_eq!(view(&state, B).duel.expect("combat").win_fame, 5);
    assert_eq!(win_fame(&a_melee_eight(duel_on(PLAIN, true))), 0);
    assert_eq!(win_fame(&progressed(&duel_on(PLAIN, true), B, 10, 3)), 0);
}

/// La mêlée, puis deux passes : nul.
fn draw(state: GameState) -> Vec<Event> {
    let state = act(&melee(state), Action::PassDuelAttack);
    assert_eq!(picker(&state), B);
    events_of(&state, &Action::PassDuelAttack)
}

// C27 — MKUE p. 13, 2.a : nul, l'agresseur revient sur sa case de départ.
#[test]
fn draw_sends_aggressor_back() {
    let state = duel_on(PLAIN, false);
    let events = draw(state.clone());
    assert!(events.contains(&Event::DuelEnded { winner: None }));
    assert_eq!(fame_gained(&events, A) + fame_gained(&events, B), 0);
    assert!(events.contains(&Event::HeroWithdrew {
        player: A,
        from: PLAIN,
        to: NEAR_KEEP,
    }));
    let state = events.iter().fold(state, apply);
    assert_eq!(state.figure(A), Some(NEAR_KEEP));
    assert_eq!(picker(&state), A);
    let events = events_of(&state, &end_turn(&state));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::ForcedWithdrawal { .. }))
    );
}

// C28 — Compendium, *PvP* S6 : B repoussé de sa forteresse, A la prend.
#[test]
fn aggressor_takes_keep_when_owner_pushed() {
    let state = a_melee_eight(duel_on(KEEP, true));
    assert_eq!(state.keep_hand_bonus(B), 1);
    let push = legal(&state)
        .into_iter()
        .find(|action| {
            matches!(
                action,
                Action::AssignDuelDamage {
                    target: DuelTarget::PushBack(_)
                }
            )
        })
        .expect("repousser");
    let state = act(&state, push);
    assert_eq!(state.shields().get(&KEEP), Some(&A));
    assert_eq!(state.keep_hand_bonus(A), 1);
    assert_eq!(state.keep_hand_bonus(B), 0);
}

// C29, C31, D2 — MKUE p. 12, 3.a ; p. 6, 2 : le défenseur complet finit son tour, puis
// l'agresseur ; le tour de B est passé.
#[test]
fn full_defender_ends_turn_then_aggressor() {
    let state = duel_on(PLAIN, true);
    let state = draw(state.clone()).iter().fold(state, apply);
    assert_eq!(picker(&state), B);
    // Après le combat, ses cartes de soin.
    let state = apply(
        state,
        &Event::DuelWoundsTaken {
            player: B,
            wounds: vec![CardId::new(DeedCard::Wound, 90)],
        },
    );
    let (state, rejuvenate) = given(&state, B, BasicAction::Rejuvenate);
    assert!(play_card(&state, rejuvenate, false, 0).is_some());
    assert!(!legal(&state).contains(&Action::AnnounceEndOfRound));
    let events = events_of(&state, &end_turn(&state));
    assert!(events.contains(&Event::TurnEnded { player: B }));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::TurnStarted { .. }))
    );
    let state = events.iter().fold(state, apply);
    assert!(state.hand(B).len() >= 5);
    assert_eq!(picker(&state), A);
    let events = events_of(&state, &end_turn(&state));
    assert!(events.contains(&Event::RoundOrderTokenFlippedBack { player: B }));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::TurnStarted { player, .. } if *player == B))
    );
    let state = events.iter().fold(state, apply);
    assert!(!state.round_order_flipped(B));
    assert_eq!(picker(&state), A);
    assert!(state.duel().is_none());
}

// C30 — MKUE p. 12, 3.b : la défense partielle s'arrête au combat, la zone de jeu reste.
#[test]
fn partial_defender_keeps_play_area_until_next_turn() {
    let state = token(&duel_on(PLAIN, false), B, BasicColor::White);
    let (state, swiftness) = given(&state, B, BasicAction::Swiftness);
    let state = played(&state, swiftness, true, 0);
    let state = act(&state, Action::DeclareDuelAttack);
    let state = act(&state, Action::DeclareDuelBlock);
    let state = act(&state, assign(DuelTarget::Hero));
    let state = act(&state, Action::EndDuelDamage);
    // A attaque, passe ; B passe : la mêlée ; deux passes : nul.
    let state = act(&state, Action::PassDuelAttack);
    let state = act(&state, Action::PassDuelAttack);
    let state = draw_from_melee(state);
    assert_eq!(picker(&state), A);
    let in_play = |state: &GameState| {
        state
            .play_area(B)
            .iter()
            .any(|played| played.card == swiftness)
    };
    assert!(in_play(&state));
    let state = act(&state, end_turn(&state));
    assert_eq!(picker(&state), B);
    assert!(in_play(&state));
    let state = act(&state, end_turn(&state));
    assert!(!in_play(&state));
    assert!(state.discard_pile(B).contains(&swiftness));
}

// Issue #533 — MKUE p. 12, 3.b ; p. 6, 3 ; Compendium, *End of Round* S5 : l'unité activée en défense
// partielle ne commence pas le tour suivant du défenseur, qui peut, ou doit, annoncer.
#[test]
fn partial_defender_may_announce_on_his_next_turn() {
    for cards in [true, false] {
        let peasants = UnitCard::new(Unit::Peasants, 1);
        let state = recruited(&duel_on(PLAIN, false), B, peasants);
        let drawn = state.deck(B).to_vec();
        let state = if cards {
            drawn.into_iter().fold(state, |state, card| {
                apply(state, &Event::CardDrawn { player: B, card })
            })
        } else {
            without_cards(state, B)
        };
        // B passe, A passe ; la mêlée, A passe : B attaque avec ses Paysans.
        let state = (0..3).fold(state, |state, _| act(&state, Action::PassDuelAttack));
        assert_eq!(picker(&state), B);
        let activate = legal(&state)
            .into_iter()
            .find(|action| matches!(action, Action::ActivateUnit { .. }))
            .expect("les Paysans servent en défense partielle");
        let state = act(&state, activate);
        let state = [
            Event::DuelEnded { winner: None },
            Event::TurnEnded { player: A },
        ]
        .iter()
        .fold(state, apply);
        let turn = state.turn() + 1;
        let state = apply(state, &Event::TurnStarted { player: B, turn });
        assert!(
            legal(&state).contains(&Action::AnnounceEndOfRound),
            "{cards}"
        );
        assert_eq!(legal(&state).len() > 1, cards);
    }
}

/// B, deck vide, se défend partiellement avec Célérité renforcée et Intimidation, `held` cartes
/// gardées en main et un jeton rouge non dépensé ; le combat est nul, c'est encore le tour de A.
fn partial_defense_played(held: usize) -> GameState {
    let state = token(&duel_on(PLAIN, false), B, BasicColor::White);
    let state = token(&state, B, BasicColor::Red);
    let deck = state.deck(B).to_vec();
    let state = deck.into_iter().fold(state, |state, card| {
        apply(state, &Event::CardDrawn { player: B, card })
    });
    let (state, swiftness) = given(&state, B, BasicAction::Swiftness);
    let others = state.hand(B).to_vec();
    let state = others
        .into_iter()
        .filter(|&card| card != swiftness)
        .skip(held)
        .fold(state, |state, card| {
            apply(state, &Event::CardDiscarded { player: B, card })
        });
    let state = played(&state, swiftness, true, 0);
    // Effets « ce tour » posés par leurs événements : Influence et réputation de fin du tour
    // (Intimidation), Mouvement (Marche).
    let card = CardId::new(DeedCard::Advanced(AdvancedAction::Intimidate), 1);
    let BasicEffect::Options { options, .. } = card.card().definition().expect("définition").basic
    else {
        panic!("effet à options");
    };
    let march = CardId::new(DeedCard::Basic(BasicAction::March), 9);
    let state = [(card, options[0]), (march, Effect::Move(2))]
        .into_iter()
        .fold(state, |state, (card, effect)| {
            let state = apply(state, &Event::CardDrawn { player: B, card });
            let play = CardPlay::Basic {
                option: 0,
                discard: None,
                mana: None,
                with: None,
                gain: None,
                die: None,
            };
            apply(
                state,
                &Event::CardPlayed {
                    player: B,
                    card,
                    play,
                    effect,
                },
            )
        });
    let state = apply(state, &Event::DuelEnded { winner: None });
    assert_eq!(picker(&state), A);
    assert_eq!(state.play_area(B).len(), 3);
    assert_eq!(state.hand(B).len(), held);
    assert!(state.deck(B).is_empty());
    assert!(state.move_points(B) > 0 && state.influence_points(B) != 0);
    assert!(!state.mana_tokens(B).is_empty());
    state
}

/// B a encore du mana en jeton, des points ou un effet « ce tour ».
fn has_turn_effects(state: &GameState) -> bool {
    !state.mana_tokens(B).is_empty()
        || state.move_points(B) > 0
        || state.influence_points(B) != 0
        || state
            .modifiers(B)
            .iter()
            .any(|modifier| modifier.duration == ModifierDuration::Turn)
}

/// Toutes les cartes de B, où qu'elles soient.
fn cards_of_b(state: &GameState) -> usize {
    state.hand(B).len()
        + state.deck(B).len()
        + state.discard_pile(B).len()
        + state.play_area(B).len()
}

// Issue #536 — MKUE p. 6, 3 à 3.c ; p. 12, 3.b : les cartes jouées en défense partielle ne commencent
// pas le tour suivant du défenseur, qui doit annoncer sans carte en main, et peut sinon.
#[test]
fn cards_played_in_partial_defense_still_allow_the_announcement() {
    let state = partial_defense_played(0);
    let state = act(&state, end_turn(&state));
    assert_eq!(picker(&state), B);
    assert_eq!(legal(&state), [Action::AnnounceEndOfRound]);

    let state = partial_defense_played(1);
    let state = act(&state, end_turn(&state));
    assert_eq!(picker(&state), B);
    assert!(legal(&state).contains(&Action::AnnounceEndOfRound));
    // Une carte jouée à son tour, elle, le commence.
    let card = state.hand(B)[0];
    let state = act(
        &state,
        Action::PlayCard {
            card,
            play: CardPlay::Sideways(SidewaysEffect::Move),
        },
    );
    assert!(!legal(&state).contains(&Action::AnnounceEndOfRound));
}

// Issue #536 — MKUE p. 6, 3 et 4 ; Compendium, *End of Round* S1 et S4 : l'annonce tient lieu de tour ;
// les cartes de la défense sont remélangées à la manche suivante, le mana et les effets « ce tour »
// perdus, sans la réputation de fin du tour.
#[test]
fn announcement_clears_the_partial_defense() {
    let state = partial_defense_played(1);
    let state = act(&state, end_turn(&state));
    let total = cards_of_b(&state);
    let reputation = state.reputation(B);
    let state = act(&state, Action::AnnounceEndOfRound);
    assert_eq!(picker(&state), A);
    assert!(state.play_area(B).is_empty());
    assert!(!has_turn_effects(&state));
    assert_eq!(state.reputation(B), reputation);
    let state = act(&state, end_turn(&state));
    assert_eq!(state.round(), 2);
    assert_eq!(state.hand(B).len() + state.deck(B).len(), total);
}

// Issue #536 — MKUE p. 6, 4 ; Compendium, *End of Round* S1 : l'annonce ne fait pas les étapes de fin du
// tour, le dé mis sur une couleur pendant la défense revient avec la Source de la manche suivante.
#[test]
fn die_set_in_partial_defense_waits_for_the_new_source() {
    let state = apply(
        partial_defense_played(1),
        &Event::DieSet {
            player: B,
            die: 0,
            color: BasicColor::Red,
        },
    );
    let state = act(&state, end_turn(&state));
    let state = act(&state, Action::AnnounceEndOfRound);
    assert_eq!(state.dice_set(B), [0]);
    let state = act(&state, end_turn(&state));
    assert_eq!(state.round(), 2);
    assert!(state.dice_set(B).is_empty());
}

// Issue #536 — MKUE p. 6, 3.d et 4 : la manche annoncée par un autre, le défenseur sans carte en main
// ni dans le deck passe son dernier tour, et ses cartes de la défense sont remélangées.
#[test]
fn partial_defender_without_cards_forfeits_his_last_turn() {
    let state = partial_defense_played(0);
    let state = apply(state, &Event::EndOfRoundAnnounced { player: A });
    let total = cards_of_b(&state);
    let events = events_of(&state, &end_turn(&state));
    assert!(events.contains(&Event::TurnForfeited { player: B }));
    let state = events.iter().fold(state, apply);
    assert_eq!(state.round(), 2);
    assert!(!has_turn_effects(&state));
    assert_eq!(state.hand(B).len() + state.deck(B).len(), total);
}

/// B, attaqué sur `hex`, se défend partiellement avec Célérité renforcée payée d'un jeton, sans points
/// restants ; le combat est nul, c'est encore le tour de A.
fn defended_partially(hex: Hex) -> GameState {
    let state = token(&duel_on(hex, false), B, BasicColor::White);
    let (state, swiftness) = given(&state, B, BasicAction::Swiftness);
    let state = played(&state, swiftness, true, 0);
    // A repart : sur une case partagée, le site ne sert pas.
    let state = apply(state, &Event::DuelEnded { winner: None });
    let state = placed(&state, A, NEAR_KEEP);
    assert_eq!(picker(&state), A);
    assert_eq!(state.play_area(B).len(), 1);
    state
}

/// Le tour de B qui suit `defended_partially`.
fn turn_after_partial_defense(hex: Hex) -> GameState {
    let state = defended_partially(hex);
    let state = act(&state, end_turn(&state));
    assert_eq!(picker(&state), B);
    assert_eq!(state.play_area(B).len(), 1);
    state
}

/// La main de B remplacée par deux Blessures.
fn only_wounds(state: GameState) -> GameState {
    let hand = state.hand(B).to_vec();
    let state = hand.into_iter().fold(state, |state, card| {
        apply(state, &Event::CardDiscarded { player: B, card })
    });
    apply(
        state,
        &Event::WoundsTaken {
            player: B,
            enemy: EnemyToken::new(Enemy::Prowlers, 1),
            wounds: (1..=2)
                .map(|copy| CardId::new(DeedCard::Wound, copy))
                .collect(),
        },
    )
}

fn end_discarding(discard: &[CardId]) -> Action {
    Action::EndTurn {
        discard: discard.to_vec(),
        reclaim: None,
        glade: None,
        steady_tempo: false,
    }
}

fn sideways_move(card: CardId) -> Action {
    Action::PlayCard {
        card,
        play: CardPlay::Sideways(SidewaysEffect::Move),
    }
}

// Issue #540 — MKUE p. 6, 5.a ; p. 12, 3.b ; Compendium, *Minimum Turn* S1 : les cartes de la défense
// partielle ne remplissent pas le tour minimum du tour suivant.
#[test]
fn cards_played_in_partial_defense_do_not_fill_the_minimum_turn() {
    let state = turn_after_partial_defense(PLAIN);
    let card = state.hand(B)[0];
    assert!(!legal(&state).contains(&end_discarding(&[])));
    refused(&state, end_discarding(&[]));
    assert!(legal(&state).contains(&end_discarding(&[card])));
    // Une carte jouée à ce tour, elle, le remplit.
    let state = act(&state, sideways_move(card));
    assert!(legal(&state).contains(&end_discarding(&[])));
}

// Issue #540 — MKUE p. 12, 3.b ; Compendium, *Turn Start* S1 : le tour qui suit une défense partielle
// n'a pas commencé, le village se pille encore.
#[test]
fn partial_defender_may_plunder_before_his_next_turn() {
    let state = turn_after_partial_defense(VILLAGE);
    assert!(legal(&state).contains(&Action::PlunderVillage));
    let state = act(&state, sideways_move(state.hand(B)[0]));
    assert!(!legal(&state).contains(&Action::PlunderVillage));
}

// Issue #540 — MKUE p. 12, 3.b ; Compendium, *Turn Start* S1 : Méditation nocturne aussi, même si la
// défense a dépensé du mana.
#[test]
fn partial_defender_may_meditate_before_his_next_turn() {
    let meditates = |state: &GameState| {
        legal(state)
            .iter()
            .any(|action| matches!(action, Action::MidnightMeditation { .. }))
    };
    let state = apply(
        turn_after_partial_defense(PLAIN),
        &Event::TacticChosen {
            player: B,
            tactic: Tactic::MidnightMeditation,
        },
    );
    assert!(!state.spent_mana_tokens(B).is_empty());
    assert!(meditates(&state));
    let state = act(&state, sideways_move(state.hand(B)[0]));
    assert!(!meditates(&state));
}

// Issue #540 — Compendium, *Resting* S4 : une main de Blessures, sans carte jouée ce tour, ne fait que
// se reposer, malgré les cartes de la défense.
#[test]
fn partial_defender_with_only_wounds_can_only_rest() {
    let state = turn_after_partial_defense(VILLAGE);
    let neighbor = VILLAGE.neighbors()[0];
    let token = state.enemy_pile(EnemyColor::Green)[0];
    let placed = Event::EnemyTokenPlaced {
        hex: neighbor,
        token,
    };
    let state = apply(state, &placed);
    let challenge = Action::Challenge { enemy: neighbor };
    assert!(legal(&state).contains(&challenge));
    assert!(legal(&state).contains(&Action::Interact));
    let state = only_wounds(state);
    assert!(!legal(&state).contains(&challenge));
    assert!(!legal(&state).contains(&Action::Interact));
    assert!(legal(&state).contains(&end_discarding(&state.hand(B)[..1])));
    assert!(!legal(&state).contains(&end_discarding(&[])));
}

// Issue #540 — MKUE p. 12, 3, 3.a et 3.b : attaqué de nouveau avant son tour (à trois joueurs ou plus),
// le défenseur partiel peut encore piller, et sa défense complète est un tour neuf.
#[test]
fn second_attack_ignores_cards_of_the_first_defense() {
    let state = defended_partially(VILLAGE);
    let from = state.figure(A).expect("figurine");
    let state = apply(
        state,
        &Event::DuelStarted {
            aggressor: A,
            defender: B,
            hex: VILLAGE,
            from,
        },
    );
    assert_eq!(picker(&state), B);
    assert!(legal(&state).contains(&Action::PlunderVillage));
    let state = act(&state, attend(true));
    let state = draw_from_melee(draw_from_melee(state));
    assert_eq!(picker(&state), B);
    assert!(can_end_turn(&state));
    assert!(!legal(&state).contains(&end_discarding(&[])));
    // Son tour est entamé par le combat : trop tard pour piller.
    assert!(!legal(&state).contains(&Action::PlunderVillage));
}

// Issue #540 — Compendium, *Turn Start* S1 : piller et Méditation nocturne se font avant le tour, dans
// l'ordre voulu.
#[test]
fn plundering_still_allows_midnight_meditation() {
    let state = apply(
        turn_after_partial_defense(VILLAGE),
        &Event::TacticChosen {
            player: B,
            tactic: Tactic::MidnightMeditation,
        },
    );
    let state = act(&state, Action::PlunderVillage);
    assert!(
        legal(&state)
            .iter()
            .any(|action| matches!(action, Action::MidnightMeditation { .. }))
    );
}

// Bilan #229 — MKUE p. 12, 3.b : la fin du combat retire les effets « pendant ce combat » des deux
// participants, y compris du défenseur partiel dont le combat est fermé.
#[test]
fn partial_defender_loses_combat_modifiers_when_duel_ends() {
    let state = token(&duel_on(PLAIN, false), B, BasicColor::White);
    let (state, swiftness) = given(&state, B, BasicAction::Swiftness);
    let state = played(&state, swiftness, true, 0);
    // Au cœur du combat n'est pas jouable en duel : on pose son effet (un bonus d'unités, durée
    // « combat ») par ses événements, comme le ferait une carte ou une capacité qui le permet.
    let card = CardId::new(DeedCard::Advanced(AdvancedAction::IntoTheHeat), 1);
    let BasicEffect::Options { options, .. } = DeedCard::Advanced(AdvancedAction::IntoTheHeat)
        .definition()
        .expect("définition")
        .basic
    else {
        panic!("effet à options");
    };
    let state = apply(state, &Event::CardDrawn { player: B, card });
    let state = apply(
        state,
        &Event::CardPlayed {
            player: B,
            card,
            play: CardPlay::Basic {
                option: 0,
                discard: None,
                mana: None,
                with: None,
                gain: None,
                die: None,
            },
            effect: options[0],
        },
    );
    let combat_modifiers = |state: &GameState, player| {
        state
            .modifiers(player)
            .iter()
            .filter(|modifier| modifier.duration == ModifierDuration::Combat)
            .count()
    };
    assert!(
        combat_modifiers(&state, B) > 0,
        "la carte pose un effet de combat"
    );
    let state = act(&state, Action::DeclareDuelAttack);
    let state = act(&state, Action::DeclareDuelBlock);
    let state = act(&state, assign(DuelTarget::Hero));
    let state = act(&state, Action::EndDuelDamage);
    let state = act(&state, Action::PassDuelAttack);
    let state = act(&state, Action::PassDuelAttack);
    let state = draw_from_melee(state);
    assert_eq!(combat_modifiers(&state, A), 0);
    assert_eq!(combat_modifiers(&state, B), 0);
}

fn draw_from_melee(state: GameState) -> GameState {
    let state = act(&state, Action::PassDuelAttack);
    act(&state, Action::PassDuelAttack)
}

// C32, L3 — MKUE p. 12, 1.d ; p. 7, 8.e : jeton retourné, pas d'attaque, retraite forcée.
#[test]
fn flipped_defender_cannot_be_attacked() {
    let state = start(Scenario::blitz_conquest());
    let state = apply(
        placed(&state, B, PLAIN),
        &Event::RoundOrderTokenFlipped { player: B },
    );
    let state = move_points(&state, 2);
    let state = act(&state, Action::MoveHero { to: PLAIN });
    assert!(!legal(&state).contains(&attack_b()));
    let events = events_of(&state, &end_turn(&state));
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::ForcedWithdrawal { player, .. } if *player == A))
    );
}

// --- Non-retour et vue ---

// C33 — MKUE p. 5, 2 : chaque fois que la décision passe à l'autre joueur.
#[test]
fn duel_steps_block_undo() {
    let state = b_ranged_three();
    let (state, determination) = given(&state, A, BasicAction::Determination);
    let action = play_card(&state, determination, false, 1).expect("Détermination");
    // La parade de A se reprend jusqu'à sa validation.
    assert!(!events_of(&state, &action).iter().any(Event::blocks_undo));
    let state = act(&state, action);
    assert!(
        events_of(&state, &Action::DeclareDuelBlock)
            .iter()
            .any(Event::blocks_undo)
    );
    for event in [
        Event::DuelStarted {
            aggressor: A,
            defender: B,
            hex: PLAIN,
            from: PORTAL,
        },
        Event::DuelAttended {
            player: B,
            full: true,
        },
        Event::DuelAttackDeclared {
            attacker: B,
            points: physical(3),
        },
        Event::DuelPassed { player: B },
        Event::DuelDamageEnded { lost: 0 },
        Event::DuelEnded { winner: None },
    ] {
        assert!(event.blocks_undo(), "{event:?}");
    }
}

// C34 — Information cachée : le combat se voit de chacun.
#[test]
fn view_shows_duel() {
    let state = token(&b_hits_a(false), B, BasicColor::White);
    for viewer in [A, B] {
        let shown = view(&state, viewer).duel.expect("combat dans la vue");
        assert_eq!((shown.aggressor, shown.defender, shown.attacker), (A, B, B));
        assert_eq!(shown.step, DuelStep::Damage);
        assert_eq!(shown.attack, Some(physical(3)));
        assert_eq!(shown.damage, 3);
        assert_eq!(
            shown.targets.first(),
            Some(&DuelTargetView {
                target: DuelTarget::Hero,
                cost: 2,
                affordable: true,
            })
        );
    }
    // La parade en cours, avec sa réduction (à distance, la moitié).
    let state = b_ranged_three();
    let (state, determination) = given(&state, A, BasicAction::Determination);
    let state = played(&state, determination, false, 1);
    let block = view(&state, B)
        .duel
        .and_then(|duel| duel.block_in_progress)
        .expect("parade en cours");
    assert_eq!((block.total, block.reduction), (2, 1));
    // Le jeton retourné, pour soi et pour les autres.
    let state = duel_on(PLAIN, true);
    assert!(view(&state, B).round_order_flipped);
    assert!(
        view(&state, A)
            .opponents
            .iter()
            .any(|other| other.player == B && other.round_order_flipped)
    );
    let state = act(&duel_on(KEEP, true), Action::PassDuelAttack);
    assert!(view(&state, A).duel.is_some_and(|duel| duel.siege_only));
}

// Issue #231 — MKUE p. 5, 3 : un dé de la Source pris par un joueur n'est plus dans la Source
// pour les autres jusqu'à la fin de son tour (p. 11, 1), le défenseur d'un combat entre joueurs
// compris : aucune action légale d'un autre joueur ne l'emploie.
#[test]
fn die_taken_by_other_player_is_not_offered() {
    let state = start(Scenario::blitz_conquest());
    let mentions = |state: &GameState, die: usize| {
        let needle = format!("Die({die})");
        legal(state)
            .iter()
            .any(|action| format!("{action:?}").contains(&needle))
    };
    let dice = state.source().len();
    let usable: Vec<usize> = (0..dice).filter(|&die| mentions(&state, die)).collect();
    assert!(!usable.is_empty(), "le test doit viser au moins un dé");
    for die in usable {
        let taken = apply(
            state.clone(),
            &Event::DieTaken {
                player: B,
                die: u8::try_from(die).unwrap(),
                color: state.source()[die],
            },
        );
        assert!(
            !mentions(&taken, die),
            "dé {die} pris par B encore offert à A"
        );
    }
}
