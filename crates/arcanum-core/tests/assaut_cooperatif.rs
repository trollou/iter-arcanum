//! Spec #197 : assaut coopératif de cité (MKUE p. 13, *Cooperative City Assault*). Tests à état
//! posé, comme `cooperation.rs` et `conquetes.rs` : la mise en place sur une graine fixe, la cité
//! et les figurines posées événement par événement.
//!
//! Joueurs des exemples : Léa (Arythea, `LEA`), Sam (Tovak, `SAM`), Max (Goldyx, `MAX`) ; le
//! fantôme est Norowas. Cité bleue de niveau 5 du royaume 6, ses défenseurs du dessus des piles
//! Violet, Violet et White, face visible.

use arcanum_core::{
    Action, BasicColor, CardPlay, CooperativeAssaultOffer, EnemyColor, Event, GameState, Hex,
    PlayerId, Scenario, Tactic, apply, legal_actions, pending_decision, view,
};
use arcanum_core::{RoundOrderFlip, opponent_flip};

mod arene;
mod cooperatif;

use arene::{CITY, NEAR_CITY, wound};
use cooperatif::*;

// --- Proposer ---

// C1 — MKUE p. 13, 2 et 3.b : toutes les répartitions, au moins un ennemi chacun.
#[test]
fn initiator_may_propose_every_split() {
    let state = two();
    assert_eq!(
        proposals(&state, LEA),
        vec![
            propose(&[(LEA, 1), (SAM, 2)]),
            propose(&[(LEA, 2), (SAM, 1)])
        ]
    );
}

// C2 — MKUE p. 13, 2.d, 3.a : invités seuls ou ensemble, dans l'ordre du tour à partir de Max ;
// l'offre dans la vue.
#[test]
fn suitable_heroes_and_offer_in_view() {
    let state = three();
    let mut got = proposals(&state, MAX);
    let mut wanted = vec![
        propose(&[(MAX, 1), (SAM, 2)]),
        propose(&[(MAX, 2), (SAM, 1)]),
        propose(&[(MAX, 1), (LEA, 2)]),
        propose(&[(MAX, 2), (LEA, 1)]),
        propose(&[(MAX, 1), (SAM, 1), (LEA, 1)]),
    ];
    got.sort_by_key(|action| format!("{action:?}"));
    wanted.sort_by_key(|action| format!("{action:?}"));
    assert_eq!(got, wanted);
    assert_eq!(
        view(&state, MAX).cooperative_assault_offer,
        Some(CooperativeAssaultOffer {
            city: CITY,
            color: BasicColor::Blue,
            level: 5,
            defenders: 3,
            partners: vec![SAM, LEA],
        })
    );
    assert_eq!(view(&state, SAM).cooperative_assault_offer, None);
}

// C3 — MKUE p. 13, 2.b : se déplacer d'abord n'empêche pas de proposer.
#[test]
fn moving_first_still_allows_a_proposal() {
    let state = move_points(&two(), 1);
    assert_eq!(proposals(&state, LEA).len(), 2);
}

// C4 — MKUE p. 13, 2.d : une main de Blessures, pas invitable.
#[test]
fn hero_without_non_wound_card_is_not_suitable() {
    let state = wounds_only(&two(), SAM);
    assert!(proposals(&state, LEA).is_empty());
    assert_eq!(view(&state, LEA).cooperative_assault_offer, None);
}

// C5 — MKUE p. 13, 2.d : le jeton d'ordre du tour retourné, pas invitable.
#[test]
fn flipped_hero_is_not_suitable() {
    let state = apply(two(), &Event::RoundOrderTokenFlipped { player: SAM });
    assert!(proposals(&state, LEA).is_empty());
}

// C6 — Compendium, *Cities* S16 : avoir déjà joué ce tour-ci de l'ordre du tour ne compte pas.
#[test]
fn hero_who_already_played_is_suitable() {
    let state = end_turn(&two());
    assert_eq!(picker(&state), SAM);
    let state = placed(&state, SAM, SAM_HEX);
    assert_eq!(
        proposals(&state, SAM),
        vec![
            propose(&[(SAM, 1), (LEA, 2)]),
            propose(&[(SAM, 2), (LEA, 1)])
        ]
    );
}

// --- Cas limites de la proposition ---

// L1 — D1 : pas d'assaut coopératif hors coopération.
#[test]
fn no_cooperative_assault_outside_cooperation() {
    let state = start(Scenario::full_conquest(), 2);
    let mut state = state;
    while let Some(choice) = pending_decision(&state).and_then(|decision| {
        legal_actions(&state, decision.player)
            .into_iter()
            .find(|action| matches!(action, Action::ChooseTactic { .. }))
    }) {
        state = act(&state, choice);
    }
    let first = picker(&state);
    let other = if first == LEA { SAM } else { LEA };
    let state = with_city(state, &GARRISON);
    let state = placed(&placed(&state, first, NEAR_CITY), other, SAM_HEX);
    assert!(proposals(&state, first).is_empty());
    assert!(refused(&state, first, &propose(&[(first, 1), (other, 2)])));
}

// L2 — MKUE p. 13, 2.a : la fin de la manche ou de la partie annoncée.
#[test]
fn no_proposal_after_round_or_game_end_announced() {
    let announced = apply(two(), &Event::EndOfRoundAnnounced { player: SAM });
    assert!(proposals(&announced, LEA).is_empty());
    let last = apply(two(), &Event::LastTurnAnnounced { player: SAM });
    assert!(proposals(&last, LEA).is_empty());
    assert!(refused(&last, LEA, &propose(&[(LEA, 1), (SAM, 2)])));
}

// L3 — MKUE p. 13, 2.b : l'action du tour déjà faite.
#[test]
fn no_proposal_after_the_turn_action() {
    let state = [
        Event::CombatStarted {
            player: LEA,
            enemies: Vec::new(),
        },
        Event::CombatEnded { player: LEA },
    ]
    .iter()
    .fold(two(), apply);
    assert!(proposals(&state, LEA).is_empty());
    assert!(refused(&state, LEA, &propose(&[(LEA, 1), (SAM, 2)])));
}

// L4 — MKUE p. 13, 2.c ; Compendium, *Cities* S9 : case partagée, loin, ou cité conquise.
#[test]
fn no_proposal_from_a_shared_or_far_space() {
    let shared = placed(&two(), SAM, NEAR_CITY);
    assert!(proposals(&shared, LEA).is_empty());
    let far = placed(&two(), LEA, FAR);
    assert!(proposals(&far, LEA).is_empty());
    let conquered = apply(
        two_with(&[]),
        &Event::CityConquered {
            hex: CITY,
            leader: SAM,
        },
    );
    assert!(proposals(&conquered, LEA).is_empty());
    assert!(refused(&far, LEA, &propose(&[(LEA, 1), (SAM, 2)])));
}

// L5 — MKUE p. 13, 2.d : inviter un héros loin ou au jeton retourné.
#[test]
fn inviting_an_unsuitable_hero_refused() {
    let far = placed(&three(), SAM, FAR);
    assert!(refused(
        &far,
        MAX,
        &propose(&[(MAX, 1), (SAM, 1), (LEA, 1)])
    ));
    assert!(!refused(&far, MAX, &propose(&[(MAX, 1), (LEA, 2)])));
    let flipped = apply(three(), &Event::RoundOrderTokenFlipped { player: LEA });
    assert!(refused(
        &flipped,
        MAX,
        &propose(&[(MAX, 1), (SAM, 1), (LEA, 1)])
    ));
}

// L6 — MKUE p. 13, 3.b : répartitions mal formées.
#[test]
fn malformed_shares_refused() {
    let state = three();
    for shares in [
        vec![(MAX, 3), (SAM, 0)],
        vec![(MAX, 1), (SAM, 1)],
        vec![(MAX, 2), (SAM, 2)],
        vec![(MAX, 1), (SAM, 1), (SAM, 1)],
        vec![(SAM, 2), (LEA, 1)],
        vec![(SAM, 1), (MAX, 2)],
        vec![(MAX, 3)],
    ] {
        assert!(refused(&state, MAX, &propose(&shares)), "{shares:?}");
    }
}

// L6 — MKUE p. 13, 3.b : un seul défenseur restant, un seul participant possible.
#[test]
fn one_defender_left_allows_no_cooperative_assault() {
    let state = two_with(&[EnemyColor::Violet]);
    assert!(proposals(&state, LEA).is_empty());
    assert_eq!(view(&state, LEA).cooperative_assault_offer, None);
}

// --- Répondre ---

fn started_shares(events: &[Event]) -> Vec<(PlayerId, Vec<arcanum_core::EnemyToken>)> {
    events
        .iter()
        .find_map(|event| match event {
            Event::CooperativeAssaultStarted { shares } => Some(shares.clone()),
            _ => None,
        })
        .expect("parts tirées")
}

// C7 — Compendium, *Cities* S15 : les invités répondent dans l'ordre du tour à partir de Max.
#[test]
fn invitees_answer_in_turn_order_from_initiator() {
    let state = proposed_by_max();
    assert_eq!(picker(&state), SAM);
    assert_eq!(legal_actions(&state, SAM), vec![ACCEPT, REFUSE]);
    let state = act(&state, ACCEPT);
    assert_eq!(picker(&state), LEA);
    assert_eq!(legal_actions(&state, LEA), vec![ACCEPT, REFUSE]);
}

// C8 — MKUE p. 13, 3.c : un refus rend la main à l'initiateur, rien ne s'est passé.
#[test]
fn refusal_gives_turn_back_to_initiator() {
    let state = proposed_by_max();
    let events = events_of(&state, &REFUSE);
    assert!(events.contains(&Event::CooperativeAssaultAnswered {
        player: SAM,
        accept: false,
    }));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::RoundOrderTokenFlipped { .. }))
    );
    let state = events.iter().fold(state, apply);
    assert_eq!(picker(&state), MAX);
    assert_eq!(view(&state, MAX).cooperative_refusal, Some(SAM));
    assert!(state.cooperative_assault().is_none());
    let legal = legal_actions(&state, MAX);
    assert!(legal.contains(&propose(&[(MAX, 1), (SAM, 1), (LEA, 1)])));
    assert!(
        legal
            .iter()
            .any(|action| matches!(action, Action::PlayCard { .. }))
    );
}

// C9 — MKUE p. 13, 4 et 5 : l'accord retourne les jetons des invités, puis les parts sont tirées.
#[test]
fn agreement_flips_invitees_and_draws_shares() {
    let state = act(&proposed_by_max(), ACCEPT);
    let defenders = state.enemy_tokens_at(CITY).to_vec();
    let events = events_of(&state, &ACCEPT);
    let flipped: Vec<PlayerId> = events
        .iter()
        .filter_map(|event| match event {
            Event::RoundOrderTokenFlipped { player } => Some(*player),
            _ => None,
        })
        .collect();
    assert_eq!(flipped, [SAM, LEA]);
    let shares = started_shares(&events);
    assert_eq!(
        shares.iter().map(|(player, _)| *player).collect::<Vec<_>>(),
        [MAX, SAM, LEA]
    );
    let mut drawn: Vec<_> = shares
        .iter()
        .flat_map(|(_, enemies)| enemies.clone())
        .collect();
    assert!(shares.iter().all(|(_, enemies)| enemies.len() == 1));
    drawn.sort();
    let mut defenders = defenders;
    defenders.sort();
    assert_eq!(drawn, defenders);
}

// C10 — MKUE p. 13, 5 ; CLAUDE.md : le tirage passe par le générateur à graine.
#[test]
fn shares_are_drawn_with_the_seeded_rng() {
    let state = act(&proposed_by_max(), ACCEPT);
    let draw = |seed| started_shares(&events_seeded(&state, &ACCEPT, seed));
    assert_eq!(draw(1), draw(1));
    assert!((2..40).any(|seed| draw(seed) != draw(1)));
}

// --- Assauts ---

/// La case d'un ennemi errant voisine de la cité, de Léa (`NEAR_CITY`) et de Sam (`SAM_HEX`).
const ROAMING: Hex = Hex::new(3, -5);

fn moves(state: &GameState, player: PlayerId) -> Vec<Action> {
    legal_actions(state, player)
        .into_iter()
        .filter(|action| {
            matches!(
                action,
                Action::MoveHero { .. } | Action::FollowRoute { .. } | Action::Explore { .. }
            )
        })
        .collect()
}

fn none_of(legal: &[Action], forbidden: fn(&Action) -> bool) -> bool {
    !legal.iter().any(forbidden)
}

// C11 — MKUE p. 13, 6.c ; Compendium, *Cities* S9 : entrer dans la cité, rien d'autre.
#[test]
fn initiator_must_enter_the_city() {
    let state = accepted_two();
    let legal = legal_actions(&state, LEA);
    assert!(none_of(&legal, |action| matches!(
        action,
        Action::EndTurn { .. } | Action::Interact | Action::AnnounceEndOfRound
    )));
    assert!(legal.contains(&Action::GiveUpCooperativeAssault));
    let state = move_points(&state, 2);
    assert_eq!(moves(&state, LEA), vec![Action::MoveHero { to: CITY }]);
}

// C12 — MKUE p. 13, 6.d : l'assaut habituel, contre sa part seulement.
#[test]
fn each_participant_fights_only_her_share() {
    let state = move_points(&accepted_two(), 2);
    let events = events_of(&state, &Action::MoveHero { to: CITY });
    assert!(events.contains(&Event::AssaultStarted {
        player: LEA,
        site: CITY,
        from: NEAR_CITY,
    }));
    assert!(events.contains(&Event::ReputationChanged {
        player: LEA,
        change: -1,
    }));
    let state = events.iter().fold(state, apply);
    let mut share = share_of(&state, LEA);
    share.sort();
    let events = events_of(&state, &Action::StartCombat);
    let mut fought = events
        .iter()
        .find_map(|event| match event {
            Event::CombatStarted { enemies, .. } => {
                Some(enemies.iter().map(|(_, token)| *token).collect::<Vec<_>>())
            }
            _ => None,
        })
        .expect("combat engagé");
    fought.sort();
    assert_eq!(fought, share);
}

// C13 — MKUE p. 13, 6.a : ses Boucliers, puis le participant suivant.
#[test]
fn next_participant_after_combat() {
    let (events, state) = fight_all(&accepted_two());
    let shields = events
        .iter()
        .filter(|event| matches!(event, Event::CityShieldPlaced { player: LEA, .. }))
        .count();
    assert_eq!(shields, 2);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::CityConquered { .. }))
    );
    assert!(events.contains(&Event::CooperativeAssaultTurn { player: SAM }));
    assert_eq!(picker(&state), SAM);
    assert!(
        legal_actions(&state, SAM)
            .iter()
            .any(|action| matches!(action, Action::PlayCard { .. }))
    );
    let state = move_points(&state, 2);
    assert_eq!(moves(&state, SAM), vec![Action::MoveHero { to: CITY }]);
}

// C14 — MKUE p. 13, 6.b ; Compendium, *Cities* S13 : le dé de Léa reste pris jusqu'à sa fin de
// tour, Sam en prend un autre.
#[test]
fn invitee_takes_a_die_initiators_die_stays_out() {
    let state = accepted_two();
    let color = state.source()[0];
    let state = apply(
        state,
        &Event::DieTaken {
            player: LEA,
            die: 0,
            color,
        },
    );
    let (_, state) = fight_all(&state);
    assert_eq!(picker(&state), SAM);
    let legal: Vec<String> = legal_actions(&state, SAM)
        .iter()
        .map(|action| format!("{action:?}"))
        .collect();
    assert!(!legal.iter().any(|action| action.contains("Die(0)")));
    assert!(legal.iter().any(|action| action.contains("Die(")));
}

/// Tranquillité, posée dans la main de Sam (l'événement de Blessures reçues met des cartes en
/// main).
fn tranquility() -> arcanum_core::CardId {
    arene::card(arcanum_core::BasicAction::Tranquility, 9)
}

// C15 — Compendium, *Cities* S18 : avant d'entrer, les effets de soin, ni exploration ni
// interaction.
#[test]
fn invitee_may_heal_before_entering() {
    let state = apply(
        sam_to_attack(),
        &Event::DuelWoundsTaken {
            player: SAM,
            wounds: vec![tranquility(), wound(3)],
        },
    );
    let legal = legal_actions(&state, SAM);
    let heal = legal
        .iter()
        .find(|action| {
            matches!(action, Action::PlayCard { card, play: CardPlay::Basic { option: 0, .. } }
                if *card == tranquility())
        })
        .expect("Tranquillité, Soin 1")
        .clone();
    assert!(none_of(&legal, |action| matches!(
        action,
        Action::Explore { .. } | Action::Interact | Action::EndTurn { .. }
    )));
    let events = events_of(&state, &heal);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::WoundsHealed { .. }))
            || legal_actions(&events.iter().fold(state, apply), SAM)
                .iter()
                .any(|action| matches!(action, Action::SpendHealing { .. }))
    );
}

fn provoked(events: &[Event], player: PlayerId) -> Vec<Hex> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::EnemiesProvoked { player: p, enemies } if *p == player => Some(enemies.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

/// Un ennemi errant vert (le dessus de sa pile : la pose ne prend que lui) posé sur `ROAMING`.
fn roaming(state: GameState) -> GameState {
    let token = roamer(&state);
    apply(
        state,
        &Event::EnemyTokenPlaced {
            token,
            hex: ROAMING,
        },
    )
}

fn roamer(state: &GameState) -> arcanum_core::EnemyToken {
    state.enemy_pile(EnemyColor::Green)[0]
}

// C16 — MKUE p. 13, 6.c : l'ennemi errant provoqué rejoint le combat de Sam.
#[test]
fn provoked_rampaging_enemy_joins_that_share() {
    let before = sam_to_attack();
    let orc = roamer(&before);
    let state = move_points(&roaming(before), 2);
    let events = events_of(&state, &Action::MoveHero { to: CITY });
    assert_eq!(provoked(&events, SAM), [ROAMING]);
    let state = act(&events.iter().fold(state, apply), Action::StartCombat);
    let tokens: Vec<_> = state
        .combat(SAM)
        .expect("combat")
        .enemies
        .iter()
        .map(|enemy| enemy.token)
        .collect();
    assert!(tokens.contains(&orc));
    assert_eq!(tokens.len(), 2);
}

// C17 — Compendium, *Cities* S12 : provoqué par Léa et survivant, il n'engage plus que Léa.
#[test]
fn rampaging_enemy_engages_only_one_participant() {
    let before = accepted_two();
    let orc = roamer(&before);
    let state = roaming(before);
    let (_, state) = fight(&state, |enemy| enemy.hex == CITY);
    assert_eq!(picker(&state), SAM);
    assert_eq!(state.enemy_tokens_at(ROAMING), [orc]);
    let state = move_points(&state, 2);
    let events = events_of(&state, &Action::MoveHero { to: CITY });
    assert!(provoked(&events, SAM).is_empty());
    let state = events.iter().fold(state, apply);
    assert!(!legal_actions(&state, SAM).contains(&Action::Challenge { enemy: ROAMING }));
}

// C18 — MKUE p. 13, 6.d ; Compendium, *Spell Cards* S3 : Secousse sur tous les ennemis ne touche
// que la part de Sam.
#[test]
fn all_enemies_effects_touch_only_own_share() {
    let tremor = arcanum_core::CardId::new(
        arcanum_core::DeedCard::Spell(arcanum_core::Spell::Tremor),
        1,
    );
    let state = sam_to_attack();
    let state = [
        Event::DuelWoundsTaken {
            player: SAM,
            wounds: vec![tremor],
        },
        Event::CrystalGained {
            player: SAM,
            color: BasicColor::Green,
        },
    ]
    .iter()
    .fold(state, apply);
    let state = act(&enter(&state), Action::StartCombat);
    let cast = legal_actions(&state, SAM)
        .into_iter()
        .find(|action| {
            matches!(action, Action::PlayCard { card, play: CardPlay::Cast { option: 1, black: None, .. } }
                if *card == tremor)
        })
        .expect("Secousse, tous les ennemis");
    let state = act(&state, cast);
    let combat = state.combat(SAM).expect("combat");
    assert_eq!(combat.enemies.len(), 1);
    assert!(!combat.enemies[0].modifiers.is_empty());
    assert!(
        state
            .combat(LEA)
            .expect("combat de Léa")
            .enemies
            .iter()
            .all(|enemy| enemy.modifiers.is_empty())
    );
}

// L7 — Compendium, *Cities* S9 : un pas ailleurs ou une exploration, refusés.
#[test]
fn only_entering_is_allowed() {
    let state = move_points(&sam_to_attack(), 3);
    let elsewhere = SAM_HEX
        .neighbors()
        .into_iter()
        .find(|&hex| hex != CITY && state.map().space(hex).is_some())
        .expect("une autre case voisine");
    assert!(refused(&state, SAM, &Action::MoveHero { to: elsewhere }));
    assert_eq!(moves(&state, SAM), vec![Action::MoveHero { to: CITY }]);
}

// L8 — seul le participant en cours a une décision.
#[test]
fn only_the_current_participant_acts() {
    let state = accepted_two();
    assert!(legal_actions(&state, SAM).is_empty());
    let state = sam_to_attack();
    assert!(legal_actions(&state, LEA).is_empty());
}

// L11 — D2 : renoncer avant d'entrer, sans combat ni Réputation perdue.
#[test]
fn participant_may_give_up_before_entering() {
    let state = sam_to_attack();
    let events = events_of(&state, &Action::GiveUpCooperativeAssault);
    assert!(events.contains(&Event::CooperativeAssaultGivenUp { player: SAM }));
    assert!(!events.iter().any(|event| matches!(
        event,
        Event::ReputationChanged { .. } | Event::AssaultStarted { .. }
    )));
    let state = events.iter().fold(state, apply);
    assert_eq!(state.figure(SAM), Some(SAM_HEX));
    assert!(state.round_order_flipped(SAM));
    assert!(state.city(CITY).is_some_and(|city| !city.is_conquered()));
}

// --- Issue et fins de tour ---

/// À 3, Max propose (1, 1, 1), Sam et Léa acceptent, chacun vainc sa part : les événements de la
/// fin du dernier combat, et l'état après eux.
fn three_conquer() -> (Vec<Event>, GameState) {
    let state = act(&act(&proposed_by_max(), ACCEPT), ACCEPT);
    let (_, state) = fight_all(&state);
    let (_, state) = fight_all(&state);
    fight_all(&state)
}

/// À 2, les deux parts vaincues.
fn two_conquer() -> (Vec<Event>, GameState) {
    fight_all(&sam_to_attack())
}

fn position<F: Fn(&Event) -> bool>(events: &[Event], wanted: F) -> usize {
    events.iter().position(wanted).expect("événement attendu")
}

// C19 — MKUE p. 13, 7 ; spec #193 : la cité tombe, les deux restent dedans.
#[test]
fn all_shares_defeated_conquers_the_city() {
    let (events, state) = two_conquer();
    assert!(events.contains(&Event::CityConquered {
        hex: CITY,
        leader: LEA,
    }));
    let conquered = position(&events, |event| {
        matches!(event, Event::CityConquered { .. })
    });
    let ended = position(&events, |event| {
        *event == Event::CooperativeAssaultCombatsEnded
    });
    assert!(conquered < ended);
    assert_eq!(state.figure(LEA), Some(CITY));
    assert_eq!(state.figure(SAM), Some(CITY));
    assert_eq!(picker(&state), LEA);
    assert!(
        legal_actions(&state, LEA)
            .iter()
            .any(|action| matches!(action, Action::EndTurn { .. }))
    );
}

// C20 — spec #193 : à égalité de Boucliers, le premier posé (l'initiateur).
#[test]
fn cooperative_leader_tie_goes_to_first_shield() {
    let (events, _) = three_conquer();
    assert!(events.contains(&Event::CityConquered {
        hex: CITY,
        leader: MAX,
    }));
}

// C21 — MKUE p. 13, 7.a ; Compendium, *Cities* S1 : un défenseur invaincu, tous reviennent.
#[test]
fn failed_cooperative_assault_withdraws_everyone() {
    let (events, state) = fight(&sam_to_attack(), |_| false);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::CityConquered { .. }))
    );
    let lea = position(&events, |event| {
        *event
            == Event::HeroWithdrew {
                player: LEA,
                from: CITY,
                to: NEAR_CITY,
            }
    });
    let sam = position(&events, |event| {
        *event
            == Event::HeroWithdrew {
                player: SAM,
                from: CITY,
                to: SAM_HEX,
            }
    });
    assert!(lea < sam);
    assert!(events.contains(&Event::CooperativeAssaultCombatsEnded));
    assert_eq!(state.figure(LEA), Some(NEAR_CITY));
    assert_eq!(
        state.city(CITY).map(|city| city.shields.clone()),
        Some(vec![LEA, LEA])
    );
    assert_eq!(state.enemy_tokens_at(CITY).len(), 1);
}

// C22 — MKUE p. 13, 7 ; Compendium, *Cities* S3 : l'ennemi errant survivant ne sauve pas la cité.
#[test]
fn city_falls_even_if_a_rampaging_enemy_survives() {
    let before = accepted_two();
    let orc = roamer(&before);
    let (_, state) = fight(&roaming(before), |enemy| enemy.hex == CITY);
    let (events, state) = fight_all(&state);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::CityConquered { .. }))
    );
    assert_eq!(state.enemy_tokens_at(ROAMING), [orc]);
}

fn turns_ended(events: &[Event]) -> Vec<PlayerId> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::TurnEnded { player } => Some(*player),
            _ => None,
        })
        .collect()
}

// C23 — Compendium, *Cities* S16 : fins de tour dans l'ordre des assauts, puis le suivant de Max.
#[test]
fn turn_order_after_cooperative_assault() {
    let (_, state) = three_conquer();
    let mut all = Vec::new();
    let mut state = state;
    for _ in 0..3 {
        let (events, after) = end_turn_events(&state);
        all.extend(events);
        state = after;
    }
    assert_eq!(turns_ended(&all), [MAX, SAM, LEA]);
    let dummy = position(&all, |event| matches!(event, Event::DummyTurnPlayed { .. }));
    let sam = position(&all, |event| {
        *event == Event::RoundOrderTokenFlippedBack { player: SAM }
    });
    let lea = position(&all, |event| {
        *event == Event::RoundOrderTokenFlippedBack { player: LEA }
    });
    let max = position(&all, |event| {
        matches!(event, Event::TurnStarted { player: MAX, .. })
    });
    assert!(dummy < sam && sam < lea && lea < max);
    assert_eq!(picker(&state), MAX);
    assert!(state.cooperative_assault().is_none());
}

// C24 — MKUE p. 13, 8 ; p. 6, 2 : à 2, Léa puis Sam finissent ; le tour de Sam est passé.
#[test]
fn two_player_assault_turn_order() {
    let (_, state) = two_conquer();
    let (first, state) = end_turn_events(&state);
    assert_eq!(turns_ended(&first), [LEA]);
    assert!(
        !first
            .iter()
            .any(|event| matches!(event, Event::TurnStarted { .. }))
    );
    assert_eq!(picker(&state), SAM);
    let (events, state) = end_turn_events(&state);
    assert_eq!(turns_ended(&events), [SAM]);
    let flipped = position(&events, |event| {
        *event == Event::RoundOrderTokenFlippedBack { player: SAM }
    });
    let lea = position(&events, |event| {
        matches!(event, Event::TurnStarted { player: LEA, .. })
    });
    assert!(flipped < lea);
    assert_eq!(picker(&state), LEA);
}

// C25 — MKUE p. 11 : le niveau de l'invité, avec ses choix, à sa fin de tour, avant celle du
// suivant.
#[test]
fn invitee_levels_up_at_own_turn_end() {
    let (_, state) = three_conquer();
    // Posé : Sam a gagné de quoi passer au niveau 2 dans son combat.
    let state = apply(
        state,
        &Event::FameGained {
            player: SAM,
            fame: 3,
        },
    );
    let (_, state) = end_turn_events(&state);
    assert_eq!(picker(&state), SAM);
    let (_, state) = end_turn_events_or_choices(&state);
    assert!(state.level(SAM) >= 2);
    assert_eq!(picker(&state), LEA);
}

/// Sam finit son tour, puis fait ses choix de niveau (la première compétence, la première action
/// avancée) tant qu'il doit choisir.
fn end_turn_events_or_choices(state: &GameState) -> (Vec<Event>, GameState) {
    let (mut all, mut state) = end_turn_events(state);
    let mut choices = 0;
    while picker(&state) == SAM {
        let legal = legal_actions(&state, SAM);
        assert!(
            legal.iter().all(|action| matches!(
                action,
                Action::ChooseSkill { .. } | Action::GainAdvancedAction { .. }
            )),
            "{legal:?}"
        );
        let events = events_of(&state, &legal[0]);
        state = events.iter().fold(state, apply);
        all.extend(events);
        choices += 1;
    }
    assert!(choices > 0, "des choix de niveau");
    (all, state)
}

// C26 — spec #194 : la manche finie, le jeton remis face visible.
#[test]
fn round_end_resets_assault_tokens() {
    let (_, state) = three_conquer();
    let round = state.round();
    let state = apply(state, &Event::RoundEnded { round });
    assert!(!state.round_order_flipped(LEA));
    assert!(!state.round_order_flipped(SAM));
}

// C27 — Compendium, *Cities* S17 ; spec #198 C22 : la dernière cité, Max conquérant ; les derniers
// tours de Sam et Léa sont passés.
#[test]
fn last_city_by_cooperative_assault() {
    let state = proposed_by_max();
    let cities = usize::from(state.scenario().expect("scénario").tile_deck().core_city);
    let others: Vec<Event> = (0..cities - 1)
        .flat_map(|i| {
            let hex = Hex::new(20 + i32::try_from(i).expect("petit"), 0);
            [
                Event::CityPlaced {
                    hex,
                    color: BasicColor::Green,
                    level: 4,
                },
                Event::CityConquered { hex, leader: LEA },
            ]
        })
        .collect();
    let state = others.iter().fold(state, apply);
    let state = act(&act(&state, ACCEPT), ACCEPT);
    let (_, state) = fight_all(&state);
    let (_, state) = fight_all(&state);
    let (events, mut state) = fight_all(&state);
    assert!(events.contains(&Event::LastTurnAnnounced { player: MAX }));
    let mut all = Vec::new();
    while state.game_end().is_none() {
        let (events, after) = end_turn_events(&state);
        all.extend(events);
        state = after;
    }
    assert_eq!(turns_ended(&all), [MAX, SAM, LEA, MAX]);
    assert!(
        !all.iter()
            .any(|event| matches!(event, Event::DummyTurnPlayed { .. }))
    );
    assert!(all.contains(&Event::RoundOrderTokenFlippedBack { player: SAM }));
    assert!(all.contains(&Event::RoundOrderTokenFlippedBack { player: LEA }));
}

// --- Tours en plus (D3) ---

/// Coopération totale à 2, le fantôme Planification (4), Sam prend `sam`, Léa `lea`, puis le
/// premier dans l'ordre du tour joue jusqu'à ce que ce soit le tour de `first` ; la cité posée,
/// Léa et Sam voisins.
fn two_tactics(sam: Tactic, lea: Tactic, first: PlayerId) -> GameState {
    let state = start(Scenario::full_cooperation(), 2);
    let state = apply(
        state,
        &Event::DummyTacticDrawn {
            tactic: Tactic::Planning,
        },
    );
    let state = take(&state, SAM, sam);
    let mut state = take(&state, LEA, lea);
    while picker(&state) != first {
        state = end_turn(&state);
    }
    let state = with_city(state, &GARRISON);
    placed(&placed(&state, LEA, NEAR_CITY), SAM, SAM_HEX)
}

fn turn_started(events: &[Event], player: PlayerId) -> bool {
    events
        .iter()
        .any(|event| matches!(event, Event::TurnStarted { player: p, .. } if *p == player))
}

// C28 — Compendium, *The Right Moment* S2 : le tour de plus de l'initiatrice, après la fin de tour
// de Sam, puis le tour passé de Sam.
#[test]
fn initiator_right_moment_after_all_turn_ends() {
    let state = two_tactics(Tactic::GreatStart, Tactic::TheRightMoment, LEA);
    let state = act(&state, Action::AnnounceRightMoment);
    let state = act(&state, propose(&[(LEA, 2), (SAM, 1)]));
    let state = act(&state, ACCEPT);
    let (_, state) = fight_all(&state);
    let (_, state) = fight_all(&state);
    let (events, state) = end_turn_events(&state);
    assert!(!turn_started(&events, LEA));
    let (events, state) = end_turn_events(&state);
    assert!(turn_started(&events, LEA));
    assert!(!events.contains(&Event::RoundOrderTokenFlippedBack { player: SAM }));
    assert_eq!(picker(&state), LEA);
    let (events, _) = end_turn_events(&state);
    assert!(events.contains(&Event::RoundOrderTokenFlippedBack { player: SAM }));
}

// C29 — Compendium, *The Right Moment* S2 : annoncé par l'invité pendant son assaut, son jeton se
// remet face visible ; il jouera normalement son prochain tour.
#[test]
fn invitee_right_moment_flips_token_back() {
    let state = two_tactics(Tactic::TheRightMoment, Tactic::EarlyBird, LEA);
    let state = act(&state, propose(&[(LEA, 2), (SAM, 1)]));
    let state = act(&state, ACCEPT);
    let (_, state) = fight_all(&state);
    assert_eq!(picker(&state), SAM);
    let events = events_of(&state, &Action::AnnounceRightMoment);
    assert!(events.contains(&Event::RoundOrderTokenFlippedBack { player: SAM }));
    let state = events.iter().fold(state, apply);
    assert!(!state.round_order_flipped(SAM));
    let (_, state) = fight_all(&state);
    let (_, state) = end_turn_events(&state);
    let (events, state) = end_turn_events(&state);
    assert!(turn_started(&events, SAM));
    assert_eq!(picker(&state), SAM);
    // Son tour normal, sans tour de plus après lui.
    let (events, state) = end_turn_events(&state);
    assert!(!turn_started(&events, SAM));
    assert_eq!(picker(&state), LEA);
}

/// Distorsion temporelle lancée par `player` : posée comme son effet de fin de tour (spec 057),
/// sans carte reprise en main.
fn time_bent(state: &GameState, player: PlayerId) -> GameState {
    apply(
        state.clone(),
        &Event::CardsReturnedToHand {
            player,
            cards: Vec::new(),
        },
    )
}

fn extra_turn_started(events: &[Event], player: PlayerId) -> bool {
    events.contains(&Event::ExtraTurnStarted { player })
}

// C28 (Distorsion temporelle) — Compendium, *Time Bending* S11 : lancée par l'initiatrice, son
// tour en plus vient après la fin de tour du dernier participant, puis le tour passé de Sam.
#[test]
fn initiator_time_bending_after_all_turn_ends() {
    let (_, state) = fight_all(&accepted_two());
    let (_, state) = fight_all(&state);
    let state = time_bent(&state, LEA);
    let (events, state) = end_turn_events(&state);
    assert!(!extra_turn_started(&events, LEA), "{events:?}");
    assert!(!turn_started(&events, LEA));
    assert_eq!(picker(&state), SAM);
    let (events, state) = end_turn_events(&state);
    assert!(extra_turn_started(&events, LEA), "{events:?}");
    assert!(!events.contains(&Event::RoundOrderTokenFlippedBack { player: SAM }));
    assert_eq!(picker(&state), LEA);
    let (events, _) = end_turn_events(&state);
    assert!(events.contains(&Event::RoundOrderTokenFlippedBack { player: SAM }));
}

// C29 (Distorsion temporelle) — Compendium, *Time Bending* S11 : lancée par l'invité, son jeton se
// remet face visible après sa fin de tour, sans tour en plus ni pioche ; il joue normalement son
// prochain tour avec les cartes reprises en main.
#[test]
fn invitee_time_bending_flips_token_back() {
    let (_, state) = fight_all(&sam_to_attack());
    let (_, state) = end_turn_events(&state);
    assert_eq!(picker(&state), SAM);
    let state = time_bent(&state, SAM);
    let (events, state) = end_turn_events(&state);
    assert!(!extra_turn_started(&events, SAM), "{events:?}");
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::CardDrawn { player, .. } if *player == SAM)),
        "{events:?}"
    );
    assert!(events.contains(&Event::RoundOrderTokenFlippedBack { player: SAM }));
    assert!(turn_started(&events, SAM));
    assert_eq!(picker(&state), SAM);
    // Son tour normal, sans tour en plus après lui.
    let (events, state) = end_turn_events(&state);
    assert!(!extra_turn_started(&events, SAM), "{events:?}");
    assert_eq!(picker(&state), LEA);
}

// --- Vue, retour en arrière ---

// C30 — la même vue pour tous pendant l'assaut ; la cause du jeton retourné.
#[test]
fn cooperative_assault_view_and_save() {
    let state = proposed_by_max();
    let expected = state.cooperative_assault().cloned();
    assert!(expected.is_some());
    for player in [LEA, SAM, MAX] {
        assert_eq!(view(&state, player).cooperative_assault, expected);
    }
    let state = act(&act(&state, ACCEPT), ACCEPT);
    let (_, state) = fight_all(&state);
    let lea = view(&state, LEA);
    assert_eq!(
        lea.cooperative_assault.as_ref(),
        state.cooperative_assault()
    );
    assert_eq!(
        lea.round_order_flip,
        Some(RoundOrderFlip::CooperativeAssault)
    );
    assert_eq!(
        opponent_flip(&view(&state, MAX), SAM),
        Some(RoundOrderFlip::CooperativeAssault)
    );
    assert_eq!(view(&state, MAX).round_order_flip, None);
}

// L9 — MKUE p. 5, 2 ; spec 024 : pas de retour avant la proposition, une réponse, le tirage ni
// le passage à un autre participant.
#[test]
fn undo_stops_at_assault_milestones() {
    for event in [
        Event::CooperativeAssaultProposed {
            initiator: LEA,
            city: CITY,
            shares: vec![(LEA, 2), (SAM, 1)],
        },
        Event::CooperativeAssaultAnswered {
            player: SAM,
            accept: true,
        },
        Event::CooperativeAssaultStarted { shares: Vec::new() },
        Event::CooperativeAssaultTurn { player: SAM },
        Event::CooperativeAssaultCombatsEnded,
    ] {
        assert!(event.blocks_undo(), "{event:?}");
    }
    assert!(!Event::CooperativeAssaultGivenUp { player: SAM }.blocks_undo());
}

// --- Essai #273 : proposer de loin avec Attaque souterraine ---
// Lancer : cargo test -p arcanum-core --test assaut_cooperatif essai_273 -- --nocapture

fn underground() -> arcanum_core::CardId {
    arcanum_core::CardId::new(
        arcanum_core::DeedCard::Spell(arcanum_core::Spell::UndergroundTravel),
        1,
    )
}

/// `card` dans la main de `player`, un cristal vert et, si `black`, un jeton de mana noir.
fn armed(state: GameState, player: PlayerId, black: bool) -> GameState {
    let mut events = vec![
        Event::DuelWoundsTaken {
            player,
            wounds: vec![underground()],
        },
        Event::CrystalGained {
            player,
            color: BasicColor::Green,
        },
    ];
    if black {
        events.push(Event::ManaTokenGained {
            player,
            color: arcanum_core::ManaColor::Black,
        });
    }
    events.iter().fold(state, apply)
}

/// Comme `two`, de nuit (posée avant le choix des tactiques) : Léa puis Sam.
fn two_by_night() -> GameState {
    let state = [
        Event::RoundStarted {
            round: 2,
            time_of_day: arcanum_core::TimeOfDay::Night,
        },
        Event::DummyTacticDrawn {
            tactic: Tactic::LongNight,
        },
    ]
    .iter()
    .fold(start(Scenario::full_cooperation(), 2), apply);
    let state = take(&state, SAM, Tactic::ManaSearch);
    let state = take(&state, LEA, Tactic::FromTheDusk);
    assert_eq!(picker(&state), LEA);
    let state = with_city(state, &GARRISON);
    placed(&placed(&state, LEA, NEAR_CITY), SAM, SAM_HEX)
}

fn casts(state: &GameState, player: PlayerId) -> Vec<(Hex, Action)> {
    legal_actions(state, player)
        .into_iter()
        .filter_map(|action| match &action {
            Action::PlayCard {
                card,
                play: CardPlay::Cast { targets, .. },
            } if *card == underground() => targets.destination.map(|to| (to, action.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn essai_273() {
    let base = two();
    let dark = two_by_night();
    for dist in 0..=4 {
        let mut n = 0;
        for space in (-9..=9)
            .flat_map(|q| (-9..=9).map(move |r| Hex::new(q, r)))
            .filter(|&hex| base.map().space(hex).is_some())
            .collect::<Vec<_>>()
        {
            let d = {
                let (q, r) = (space.q - CITY.q, space.r - CITY.r);
                (q.abs() + r.abs() + (q + r).abs()) / 2
            };
            if d != dist || space == SAM_HEX || space == CITY {
                continue;
            }
            for (label, time) in [("jour", false), ("nuit", true)] {
                let state = placed(if time { &dark } else { &base }, LEA, space);
                let state = armed(state, LEA, true);
                let count = if picker(&state) == LEA {
                    proposals(&state, LEA).len()
                } else {
                    99
                };
                println!("distance {dist} {space:?} {label} : {count} propositions");
                n += 1;
            }
        }
        println!("--- {dist} : {n}");
    }
}

/// De loin : Léa au village, de nuit, avec le sort, propose (2, 1) ; Sam accepte ; elle lance le sort.
#[test]
fn essai_273_deroule() {
    let start = Hex::new(2, -3);
    let state = armed(placed(&two_by_night(), LEA, start), LEA, true);
    let state = act(&act(&state, propose(&[(LEA, 2), (SAM, 1)])), ACCEPT);
    let points = move_points(&state, 5);
    println!("pas avec 5 points {:?}", moves(&points, LEA));
    let cast = casts(&state, LEA)
        .into_iter()
        .find(|(to, _)| *to == CITY)
        .expect("cité")
        .1;
    let state = act(&roaming(state), cast);
    println!(
        "défi {}",
        legal_actions(&state, LEA).contains(&Action::Challenge { enemy: ROAMING })
    );
    println!("vue de Sam {:?}", view(&state, SAM).cooperative_assault);
    let state = act(&state, Action::StartCombat);
    println!(
        "ennemis {:?}",
        state
            .combat(LEA)
            .expect("combat")
            .enemies
            .iter()
            .map(|e| (e.token.enemy(), e.site_fortified))
            .collect::<Vec<_>>()
    );
    let state = apply(
        state,
        &Event::CombatPhaseStarted {
            player: LEA,
            phase: arcanum_core::CombatPhase::Attack,
        },
    );
    let state = act(&state, Action::EndCombat);
    assert_eq!(picker(&state), SAM);
    let state = act(&enter(&state), Action::StartCombat);
    println!(
        "ennemis de Sam {:?}",
        state
            .combat(SAM)
            .expect("combat")
            .enemies
            .iter()
            .map(|e| (e.token.enemy(), e.site_fortified))
            .collect::<Vec<_>>()
    );
    let state = apply(
        state,
        &Event::CombatPhaseStarted {
            player: SAM,
            phase: arcanum_core::CombatPhase::Attack,
        },
    );
    let events = events_of(&state, &Action::EndCombat);
    println!("fin {events:?}");
}

/// Un invité voisin avec le sort : où le sort peut-il l'emmener avant son entrée ? (défaut de la spec #197)
#[test]
fn essai_273_invite() {
    let (_, state) = fight_all(&act(
        &act(
            &armed(two_by_night(), SAM, true),
            propose(&[(LEA, 2), (SAM, 1)]),
        ),
        ACCEPT,
    ));
    assert_eq!(picker(&state), SAM);
    let to: std::collections::BTreeSet<_> =
        casts(&state, SAM).into_iter().map(|(to, _)| to).collect();
    println!("arrivées du sort de Sam {to:?}");
}

/// Distorsion spatiale lancée, puis proposer à deux cases ; une seconde cité à portée du sort.
#[test]
fn essai_273_distorsion_et_deux_cites() {
    let bending = arcanum_core::CardId::new(
        arcanum_core::DeedCard::Spell(arcanum_core::Spell::SpaceBending),
        1,
    );
    let state = placed(&two(), LEA, Hex::new(2, -3));
    let state = [
        Event::DuelWoundsTaken {
            player: LEA,
            wounds: vec![bending],
        },
        Event::CrystalGained {
            player: LEA,
            color: BasicColor::Blue,
        },
    ]
    .iter()
    .fold(state, apply);
    println!("avant le sort {}", proposals(&state, LEA).len());
    let cast = legal_actions(&state, LEA)
        .into_iter()
        .find(|action| {
            matches!(action,
        Action::PlayCard { card, play: CardPlay::Cast { black: None, .. } } if *card == bending)
        })
        .expect("Distorsion spatiale");
    let state = act(&state, cast);
    println!("après le sort {}", proposals(&state, LEA).len());
    let state = act(&act(&state, propose(&[(LEA, 2), (SAM, 1)])), ACCEPT);
    let state = move_points(&state, 5);
    println!("pas {:?}", moves(&state, LEA));
    let state = act(&state, Action::MoveHero { to: CITY });
    println!(
        "entrée, départ {:?}",
        state.assault(LEA).map(|assault| assault.from)
    );
}

/// Les terrains autour de la case d'où le sort n'atteint pas la cité, et Vol avant d'entrer.
#[test]
fn essai_273_terrains_et_vol() {
    let state = two_by_night();
    for (q, r) in [(4, -2), (4, -3), (4, -4), (3, -3), (3, -4)] {
        let hex = Hex::new(q, r);
        println!("{hex:?} {:?}", state.map().space(hex));
    }
    let state = apply(
        sam_to_attack(),
        &Event::SkillGained {
            player: SAM,
            skill: arcanum_core::Skill::Flight,
        },
    );
    for action in legal_actions(&state, SAM) {
        if format!("{action:?}").contains("Flight") {
            println!("{action:?}");
        }
    }
}
