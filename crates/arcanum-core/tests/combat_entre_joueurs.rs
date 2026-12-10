//! Scénarios de la spec #194 : combat entre joueurs en Conquête éclair et totale. Tests à état
//! posé (ADR 0006) : Conquête éclair à 2, Arythea (A) puis Norowas (B), tactiques choisies ; les
//! figurines, mains et unités sont posées par des événements, jamais ce qu'un cas vérifie.

use arcanum_core::{
    Action, ActionError, BasicAction, CardId, CardPlay, DeedCard, Event, GameConfig, GameRngs,
    GameState, Hero, Hex, PlayerId, Scenario, SidewaysEffect, Tactic, TileId, TilePosition, apply,
    decide, legal_actions, new_game, pending_decision,
};
use arcanum_core::{Artifact, CommonCard, DuelTarget, Offer, Unit, UnitCard};
use arcanum_core::{BasicColor, DuelPhase, ElementPoints, Enemy, EnemyToken, ManaColor, Skill};
use arcanum_core::{DuelStep, DuelTargetView, view};

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

/// Une plaine voisine du portail, et une autre plaine voisine des deux.
const PLAIN: Hex = Hex::new(1, 0);
const PORTAL: Hex = Hex::new(0, 0);

const KEEP: Hex = Hex::new(7, -5);
const NEAR_KEEP: Hex = Hex::new(6, -5);

fn start(scenario: Scenario) -> GameState {
    let config = GameConfig {
        heroes: vec![Hero::Arythea, Hero::Norowas],
        ..GameConfig::solo(7, scenario, Hero::Arythea)
    };
    let events = new_game(&config, &mut config.rngs());
    let state = events.iter().fold(GameState::default(), apply);
    choose_tactics(&state)
}

/// A prend Lève-tôt (1), B Planification (4) : A joue avant B.
fn choose_tactics(state: &GameState) -> GameState {
    let mut state = state.clone();
    while pending_tactic(&state) {
        let player = picker(&state);
        let wanted = if player == A {
            Tactic::EarlyBird
        } else {
            Tactic::Planning
        };
        state = act(&state, Action::ChooseTactic { tactic: wanted });
    }
    state
}

fn pending_tactic(state: &GameState) -> bool {
    legal_actions(state, picker(state))
        .iter()
        .any(|action| matches!(action, Action::ChooseTactic { .. }))
}

/// Le joueur qui doit choisir.
fn picker(state: &GameState) -> PlayerId {
    pending_decision(state).expect("une décision attend").player
}

fn events_of(state: &GameState, action: &Action) -> Vec<Event> {
    decide(state, picker(state), action, &mut GameRngs::new(0))
        .unwrap_or_else(|error| panic!("{action:?} doit être légale : {error:?}"))
}

fn act(state: &GameState, action: Action) -> GameState {
    events_of(state, &action).iter().fold(state.clone(), apply)
}

#[allow(dead_code)]
fn refused(state: &GameState, action: Action) {
    assert_eq!(
        decide(state, picker(state), &action, &mut GameRngs::new(0)),
        Err(ActionError::NotLegal),
        "{action:?} doit être refusée"
    );
}

/// État posé : la figurine de `player` sur `to`.
fn placed(state: &GameState, player: PlayerId, to: Hex) -> GameState {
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

/// Le joueur dont c'est le tour joue `count` cartes de côté pour le déplacement.
fn move_points(state: &GameState, count: usize) -> GameState {
    let player = picker(state);
    let cards: Vec<_> = state.hand(player).iter().take(count).copied().collect();
    cards.into_iter().fold(state.clone(), |state, card| {
        act(
            &state,
            Action::PlayCard {
                card,
                play: CardPlay::Sideways(SidewaysEffect::Move),
            },
        )
    })
}

fn legal(state: &GameState) -> Vec<Action> {
    legal_actions(state, picker(state))
}

fn can_end_turn(state: &GameState) -> bool {
    legal(state)
        .iter()
        .any(|action| matches!(action, Action::EndTurn { .. }))
}

fn attack_b() -> Action {
    Action::AttackPlayer { defender: B }
}

/// P1 : B sur la plaine voisine du portail, A (au portail) y entre.
fn a_on_b() -> GameState {
    let state = start(Scenario::blitz_conquest());
    assert_eq!(picker(&state), A);
    let state = placed(&state, B, PLAIN);
    let state = move_points(&state, 2);
    act(&state, Action::MoveHero { to: PLAIN })
}

/// `card` posée dans la main de `player`, tirée de son deck s'il ne l'a pas déjà.
#[allow(dead_code)]
fn given(state: &GameState, player: PlayerId, action: BasicAction) -> (GameState, CardId) {
    let card = DeedCard::Basic(action);
    if let Some(&held) = state.hand(player).iter().find(|held| held.card() == card) {
        return (state.clone(), held);
    }
    let drawn = *state
        .deck(player)
        .iter()
        .find(|held| held.card() == card)
        .unwrap_or_else(|| panic!("{action:?} dans le deck de {player:?}"));
    (
        apply(
            state.clone(),
            &Event::CardDrawn {
                player,
                card: drawn,
            },
        ),
        drawn,
    )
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

/// La campagne 3 en 2A, sa forteresse conquise par B, B dedans ; A à côté, deck en main.
fn keep_of_b() -> GameState {
    let state = start(Scenario::blitz_conquest());
    let events = [
        Event::TileRevealed {
            tile: TileId::Countryside(3),
            position: TilePosition::from_lattice(2, 0),
        },
        Event::SiteConquered {
            player: B,
            hex: KEEP,
        },
    ];
    let state = events.iter().fold(state, apply);
    let state = placed(&placed(&state, A, NEAR_KEEP), B, KEEP);
    let deck = state.deck(A).to_vec();
    deck.into_iter().fold(state, |state, card| {
        apply(state, &Event::CardDrawn { player: A, card })
    })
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

// --- Défense ---

const VILLAGE: Hex = Hex::new(5, -3);
const GLADE: Hex = Hex::new(0, -3);

/// État posé : la campagne 3 révélée, B sur `hex` (son tour d'avant fini là), A l'y rejoint et
/// l'attaque.
fn attacked_on(hex: Hex) -> GameState {
    let state = keep_of_b();
    let state = apply(placed(&state, B, hex), &Event::TurnEnded { player: B });
    let state = placed(&state, A, hex);
    act(&state, attack_b())
}

fn attend(full: bool) -> Action {
    Action::AttendDuel { full }
}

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

/// A attaque B sur `hex` ; B choisit sa défense.
fn duel_on(hex: Hex, full: bool) -> GameState {
    act(&attacked_on(hex), attend(full))
}

fn token(state: &GameState, player: PlayerId, color: BasicColor) -> GameState {
    apply(
        state.clone(),
        &Event::ManaTokenGained {
            player,
            color: ManaColor::Basic(color),
        },
    )
}

/// La carte `card` jouée par le joueur qui doit choisir, renforcée ou non, option `option`.
fn play_card(state: &GameState, card: CardId, strong: bool, option: u8) -> Option<Action> {
    legal(state).into_iter().find(|action| match action {
        Action::PlayCard {
            card: played,
            play: CardPlay::Basic { option: o, .. },
        } => !strong && *played == card && *o == option,
        Action::PlayCard {
            card: played,
            play: CardPlay::Strong { option: o, .. },
        } => strong && *played == card && *o == option,
        _ => false,
    })
}

fn played(state: &GameState, card: CardId, strong: bool, option: u8) -> GameState {
    let action = play_card(state, card, strong, option)
        .unwrap_or_else(|| panic!("{card:?} jouable ({strong}, {option})"));
    act(state, action)
}

fn physical(amount: u32) -> ElementPoints {
    ElementPoints {
        physical: amount,
        ..ElementPoints::default()
    }
}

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

/// B (défenseur complet) attaque le premier avec Célérité renforcée (Attaque à distance 3), payée
/// d'un jeton blanc, et valide.
fn b_ranged_three() -> GameState {
    let state = token(&duel_on(PLAIN, true), B, BasicColor::White);
    let (state, swiftness) = given(&state, B, BasicAction::Swiftness);
    let state = played(&state, swiftness, true, 0);
    let events = events_of(&state, &Action::DeclareDuelAttack);
    assert_eq!(
        events.first(),
        Some(&Event::DuelAttackDeclared {
            attacker: B,
            points: physical(3),
        })
    );
    events.iter().fold(state, apply)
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

fn assign(target: DuelTarget) -> Action {
    Action::AssignDuelDamage { target }
}

fn wounds_in_hand(state: &GameState, player: PlayerId) -> usize {
    state
        .hand(player)
        .iter()
        .filter(|card| card.card().is_wound())
        .count()
}

/// À distance, A pare l'Attaque à distance 3 de B avec `block` points de Détermination (0 ou 2) :
/// B assigne les dégâts restants.
fn b_hits_a(block: bool) -> GameState {
    let mut state = b_ranged_three();
    if block {
        let (blocked, determination) = given(&state, A, BasicAction::Determination);
        state = played(&blocked, determination, false, 1);
    }
    act(&state, Action::DeclareDuelBlock)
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

/// État posé : l'unité mise sur le dessus de sa pioche, dans l'offre, puis recrutée gratuitement.
fn recruited(state: &GameState, player: PlayerId, unit: UnitCard) -> GameState {
    let card = CommonCard::Unit(unit);
    let deck = card.deck();
    let mut order: Vec<CommonCard> = state.common_deck(deck).to_vec();
    order.retain(|other| *other != card);
    order.insert(0, card);
    [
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
    ]
    .iter()
    .fold(state.clone(), apply)
}

/// En mêlée, A attaque B de 8 (Rage renforcée 4, Polyvalence 2, deux cartes de côté) ; B ne pare
/// pas : A assigne 8 dégâts.
fn a_melee_eight(state: GameState) -> GameState {
    a_melee(state, 2)
}

/// En mêlée, A attaque B de 6 plus `sideways` cartes de côté ; B ne pare pas.
fn a_melee(state: GameState, sideways: usize) -> GameState {
    let state = act(&state, Action::PassDuelAttack);
    let state = act(&state, Action::PassDuelAttack);
    assert_eq!(picker(&state), A);
    let state = token(&state, A, BasicColor::Red);
    let (state, rage) = given(&state, A, BasicAction::Rage);
    let (state, versatility) = given(&state, A, BasicAction::BattleVersatility);
    let state = played(&state, rage, true, 0);
    let mut state = played(&state, versatility, false, 0);
    for _ in 0..sideways {
        let sideways = legal(&state)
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
        state = act(&state, sideways);
    }
    let state = act(&state, Action::DeclareDuelAttack);
    act(&state, Action::DeclareDuelBlock)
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

/// La mêlée commence, A attaque (deux passes à distance).
fn melee(state: GameState) -> GameState {
    let state = act(&state, Action::PassDuelAttack);
    act(&state, Action::PassDuelAttack)
}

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

fn ruby_ring() -> CardId {
    CardId::new(DeedCard::Artifact(Artifact::RubyRing), 1)
}

fn banner() -> CardId {
    CardId::new(DeedCard::Artifact(Artifact::BannerOfProtection), 1)
}

/// État posé : l'Anneau de rubis dans la défausse de B, la Bannière de protection sur ses
/// Paysans (armure 3 + 1) ; A attaque de 9 en mêlée.
fn b_with_artifacts() -> (UnitCard, GameState) {
    let peasants = UnitCard::new(Unit::Peasants, 1);
    let state = recruited(&duel_on(PLAIN, true), B, peasants);
    let state = [
        Event::CardDrawn {
            player: B,
            card: ruby_ring(),
        },
        Event::CardDiscarded {
            player: B,
            card: ruby_ring(),
        },
        Event::CardDrawn {
            player: B,
            card: banner(),
        },
        Event::BannerAssigned {
            player: B,
            card: banner(),
            unit: peasants,
        },
    ]
    .iter()
    .fold(state, apply);
    (peasants, a_melee(state, 3))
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

// --- Issue et après ---

/// État posé : la Gloire et le niveau de `player`.
fn progressed(state: &GameState, player: PlayerId, fame: u32, level: u8) -> GameState {
    let mut events = vec![Event::EnemiesDefeated {
        player,
        enemies: Vec::new(),
        fame,
    }];
    events.extend((2..=level).map(|level| Event::LevelGained { player, level }));
    events.iter().fold(state.clone(), apply)
}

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

/// La mêlée, puis deux passes : nul.
fn draw(state: GameState) -> Vec<Event> {
    let state = act(&melee(state), Action::PassDuelAttack);
    assert_eq!(picker(&state), B);
    events_of(&state, &Action::PassDuelAttack)
}

fn end_turn(state: &GameState) -> Action {
    legal(state)
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { .. }))
        .expect("finir le tour")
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
