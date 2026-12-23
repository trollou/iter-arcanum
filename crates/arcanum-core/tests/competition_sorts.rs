//! Scénarios de la spec #206 : les quatre sorts compétitifs contre les autres joueurs. Tests à état
//! posé (`rivaux/mod.rs`).

use arcanum_core::{
    Action, ActionError, AdvancedAction, Artifact, BasicAction, BasicColor, CardId, CardPlay,
    CastTargets, CommonCard, CommonDeck, DeedCard, Event, GameRngs, GameState, ManaColor,
    ManaPayment, ModifierKind, Offer, PlayerId, RivalEffect, RivalSource, RivalStage, ShownHand,
    Spell, TurnFact, Unit, UnitCard, apply, decide, legal_actions, view,
};

mod rivaux;

use rivaux::*;

fn lost(player: PlayerId, color: BasicColor) -> Event {
    Event::CrystalLost {
        by: A,
        spell: spell(Spell::ManaMeltdown),
        player,
        color,
    }
}

fn wound_of(card: Spell, to: PlayerId) -> Event {
    Event::WoundGiven {
        from: A,
        to,
        source: RivalSource::Card(spell(card)),
        payment: None,
    }
}

fn discarded(player: PlayerId, card: CardId) -> Event {
    Event::CardDiscardedByOther {
        by: A,
        spell: spell(Spell::MindRead),
        player,
        card,
    }
}

fn is_lost(event: &Event) -> bool {
    matches!(event, Event::CrystalLost { .. })
}

// --- Fuite de mana, Brûlure de mana ---

// C28 — carte Mana Meltdown.
#[test]
fn mana_meltdown_takes_a_crystal_or_wounds() {
    let state = crystals(&day(3), B, &[BasicColor::Red, BasicColor::Green]);
    let (events, after) = cast(&state, Spell::ManaMeltdown, false, 0);
    let taken: Vec<&Event> = events.iter().filter(|event| is_lost(event)).collect();
    let [
        Event::CrystalLost {
            player: B, color, ..
        },
    ] = taken[..]
    else {
        panic!("un cristal de B : {taken:?}");
    };
    assert_eq!(after.inventory(B).crystals(*color), 0);
    let left: u8 = [BasicColor::Red, BasicColor::Green]
        .iter()
        .map(|&color| after.inventory(B).crystals(color))
        .sum();
    assert_eq!(left, 1);
    assert_eq!(given_wounds(&events), [wound_of(Spell::ManaMeltdown, C)]);
    assert_eq!(wounds(&after, C), 1);
    assert_eq!(wounds(&after, B), 0);
    assert!(view(&after, A).turn_facts.contains(&TurnFact::CrystalLost {
        player: B,
        color: *color
    }));
}

// C29 — Compendium, *Mana Meltdown* S2.
#[test]
fn mana_meltdown_draw_is_weighted() {
    let red = BasicColor::Red;
    let state = crystals(&day(2), B, &[red, red, red, BasicColor::Green]);
    let state = armed(&state, Spell::ManaMeltdown);
    let action = cast_action(&state, Spell::ManaMeltdown, false, 0);
    let draws = 400;
    let reds = (0..draws)
        .filter(|&seed| events_seeded(&state, &action, seed).contains(&lost(B, red)))
        .count();
    assert!((260..=340).contains(&reds), "{reds} rouges sur {draws}");
}

// C30 — Compendium, *Mana Meltdown* S1.
#[test]
fn mana_meltdown_caster_picks_one_lost_crystal() {
    let state = crystals(&day(3), B, &[BasicColor::Red]);
    let state = crystals(&state, C, &[BasicColor::Green]);
    let (events, state) = cast(&state, Spell::ManaMeltdown, false, 0);
    assert!(events.contains(&lost(B, BasicColor::Red)));
    assert!(events.contains(&lost(C, BasicColor::Green)));
    assert_eq!(picker(&state), A);
    let take = |color| Action::TakeLostCrystal { color };
    assert_eq!(
        legal(&state),
        [
            take(BasicColor::Red),
            take(BasicColor::Green),
            Action::DeclineInteraction
        ]
    );
    let red = act(&state, take(BasicColor::Red));
    assert_eq!(red.inventory(A).crystals(BasicColor::Red), 1);
    assert!(red.rival_effect().is_none());
    let none = act(&state, Action::DeclineInteraction);
    assert_eq!(none.inventory(A).crystals(BasicColor::Red), 0);
    assert!(none.rival_effect().is_none());
    // Personne n'a perdu de cristal : pas de décision.
    let (events, state) = cast(&day(3), Spell::ManaMeltdown, false, 0);
    assert!(!events.iter().any(is_lost));
    assert!(state.rival_effect().is_none());
    assert_eq!((wounds(&state, B), wounds(&state, C)), (1, 1));
}

// C31 — carte Mana Radiance.
#[test]
fn mana_radiance_wounds_everyone() {
    let red = BasicColor::Red;
    let state = crystals(&night(3), A, &[red]);
    let state = crystals(&crystals(&state, B, &[red, red]), C, &[BasicColor::Blue]);
    let state = armed(&state, Spell::ManaMeltdown);
    // Payée par les jetons : le cristal rouge de A compte.
    let radiance = casts(&state, Spell::ManaMeltdown, true, option_of(red))
        .into_iter()
        .find(|action| {
            matches!(
                action,
                Action::PlayCard {
                    play: CardPlay::Cast {
                        mana: ManaPayment::Token,
                        black: Some(ManaPayment::Token),
                        ..
                    },
                    ..
                }
            )
        })
        .expect("payée par les jetons");
    let state = act(&state, radiance);
    assert_eq!([A, B, C].map(|player| wounds(&state, player)), [1, 2, 0]);
    assert_eq!(state.inventory(A).crystals(red), 3);
    assert_eq!(state.inventory(B).crystals(red), 2);
}

// --- Malédiction de mana ---

/// A garde un dé bleu par Malédiction de mana (renforcée) ou Puits de mana ; au tour de B.
fn claimed(strong: bool, players: usize) -> GameState {
    let state = source(&night(players), &[BLUE; 5]);
    let (_, state) = cast(&state, Spell::ManaClaim, strong, 0);
    pass(&state)
}

fn stamina() -> CardId {
    basic(BasicAction::Stamina, 1)
}

fn two_blues(state: &GameState) -> GameState {
    with_hand(state, B, &[stamina(), basic(BasicAction::Stamina, 2)])
}

fn curse_wound(color: ManaColor) -> Event {
    Event::WoundGiven {
        from: A,
        to: B,
        source: RivalSource::Card(spell(Spell::ManaClaim)),
        payment: Some(color),
    }
}

// C32 — carte Mana Curse.
#[test]
fn mana_curse_wounds_once_per_turn() {
    let state = two_blues(&claimed(true, 2));
    let curses = view(&state, B).curses;
    assert_eq!((curses[0].owner, curses[0].color), (A, BasicColor::Blue));
    assert_eq!(view(&state, B).payment_wounds, [(BLUE, 1)]);
    let (first, state) = strong_with(&state, stamina(), BLUE);
    assert_eq!(given_wounds(&first), [curse_wound(BLUE)]);
    let (second, state) = strong_with(&state, basic(BasicAction::Stamina, 2), BLUE);
    assert!(given_wounds(&second).is_empty());
    let state = two_blues(&until(&state, B));
    let (third, _) = strong_with(&state, stamina(), BLUE);
    assert_eq!(given_wounds(&third), [curse_wound(BLUE)]);
}

// C33 — carte Mana Claim.
#[test]
fn mana_claim_wounds_nobody() {
    let state = two_blues(&claimed(false, 2));
    assert!(state.curses(B).is_empty());
    let (events, _) = strong_with(&state, stamina(), BLUE);
    assert!(given_wounds(&events).is_empty());
}

// C34 — Malédiction de mana et Mana imposé s'ajoutent.
#[test]
fn mana_curse_and_exploit_add_up() {
    let state = source(&exploiting(&night(2), RED), &[BLUE; 5]);
    let (_, state) = cast(&state, Spell::ManaClaim, true, 0);
    let state = two_blues(&pass(&state));
    assert_eq!(state.payment_wounds(B, BLUE), 2);
    let (events, state) = strong_with(&state, stamina(), BLUE);
    let mut given = given_wounds(&events);
    assert_eq!(given.len(), 2);
    given.retain(|event| *event != curse_wound(BLUE));
    assert_eq!(given, [exploit_wound(B, BLUE)]);
    assert_eq!(wounds(&state, B), 2);
}

// C35 — carte Mana Curse : jusqu'à la fin de la manche.
#[test]
fn mana_curse_ends_with_the_round() {
    let state = claimed(true, 2);
    assert_eq!(state.curses(B).len(), 1);
    let state = apply(state, &Event::RoundEnded { round: 2 });
    assert!(state.curses(B).is_empty());
    assert_eq!(state.payment_wounds(B, BLUE), 0);
    assert!(
        !state
            .modifiers(A)
            .iter()
            .any(|modifier| matches!(modifier.kind, ModifierKind::ManaCurse(_)))
    );
}

// --- Lecture d'esprit, Vol d'esprit ---

const BLUE_CRYSTAL: BasicColor = BasicColor::Blue;

/// A lance Lecture (ou Vol) d'esprit en bleu.
fn mind(state: &GameState, steal: bool) -> (Vec<Event>, GameState) {
    cast(state, Spell::MindRead, steal, option_of(BLUE_CRYSTAL))
}

fn march() -> CardId {
    basic(BasicAction::March, 1)
}

fn determination() -> CardId {
    basic(BasicAction::Determination, 1)
}

// C36 — carte Mind Read.
#[test]
fn mind_read_discards_a_single_match() {
    let state = with_hand(&day(2), B, &[march(), stamina(), wound(1)]);
    let (events, state) = mind(&state, false);
    assert!(events.contains(&Event::CrystalGained {
        player: A,
        color: BLUE_CRYSTAL,
    }));
    assert!(events.contains(&discarded(B, stamina())));
    assert_eq!(state.hand(B), [march(), wound(1)]);
    assert!(state.discard_pile(B).contains(&stamina()));
    assert!(state.rival_effect().is_none());
    assert_eq!(picker(&state), A);
    assert!(
        view(&state, A)
            .turn_facts
            .contains(&TurnFact::CardDiscarded {
                player: B,
                card: stamina()
            })
    );
}

// C37 — carte Mind Read ; spec #206, D2.
#[test]
fn mind_read_victim_chooses_the_discard() {
    let hand = [stamina(), march(), determination()];
    let (events, state) = mind(&with_hand(&day(2), B, &hand), false);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::CardDiscardedByOther { .. }))
    );
    assert_eq!(picker(&state), B);
    let discard = |card| Action::DiscardForRival { card };
    assert_eq!(
        legal(&state),
        [discard(stamina()), discard(determination())]
    );
    assert_eq!(
        decide(&state, B, &discard(march()), &mut GameRngs::new(0)),
        Err(ActionError::NotLegal)
    );
    assert_eq!(
        decide(
            &state,
            B,
            &Action::DeclineInteraction,
            &mut GameRngs::new(0)
        ),
        Err(ActionError::NotLegal)
    );
    assert!(legal_actions(&state, A).is_empty());
    let events = events_of(&state, &discard(determination()));
    assert_eq!(events, [discarded(B, determination())]);
    let state = after(&state, &events);
    assert_eq!(state.hand(B), [stamina(), march()]);
    assert_eq!(picker(&state), A);
    assert!(state.rival_effect().is_none());
    // Deux exemplaires de la même carte : pas de choix.
    let twins = [stamina(), basic(BasicAction::Stamina, 2)];
    let (events, state) = mind(&with_hand(&day(2), B, &twins), false);
    assert!(events.contains(&discarded(B, stamina())));
    assert_eq!(state.hand(B).len(), 1);
    assert_eq!(picker(&state), A);
}

// C38 — carte Mind Read.
#[test]
fn mind_read_reveals_a_hand_without_match() {
    let hand = [march(), wound(1)];
    let (events, state) = mind(&with_hand(&day(3), B, &hand), false);
    assert!(events.contains(&Event::HandRevealed {
        by: A,
        player: B,
        cards: hand.to_vec(),
    }));
    assert_eq!(state.hand(B), hand);
    let shown = ShownHand {
        player: B,
        by: A,
        cards: hand.to_vec(),
    };
    for player in [A, B, C] {
        assert!(view(&state, player).shown_hands.contains(&shown));
    }
    // Avant la suite du tour de A, C a répondu s'il le devait.
    let state = if picker(&state) == C {
        act(&state, legal(&state)[0].clone())
    } else {
        state
    };
    assert!(pass(&state).shown_hands().is_empty());
}

// C39 — carte Mind Read : dans l'ordre du tour, après le lanceur.
#[test]
fn mind_read_victims_answer_in_turn_order() {
    let two = |state: &GameState, player| with_hand(state, player, &[stamina(), determination()]);
    // À 3, au tour de B : C puis A.
    let state = pass(&day(3));
    assert_eq!(picker(&state), B);
    let (_, state) = mind(&two(&two(&state, A), C), false);
    assert_eq!(picker(&state), C);
    let state = act(&state, legal(&state)[0].clone());
    assert_eq!(picker(&state), A);
    let state = act(&state, legal(&state)[0].clone());
    assert_eq!(picker(&state), B);
    // À 4 : C, au milieu, n'a rien à choisir ; sa défausse suit celle de B.
    let state = with_hand(&two(&two(&day(4), B), D), C, &[determination()]);
    let (_, state) = mind(&state, false);
    assert_eq!(picker(&state), B);
    assert_eq!(state.hand(C), [determination()]);
    let events = events_of(&state, &Action::DiscardForRival { card: stamina() });
    assert_eq!(
        events,
        [discarded(B, stamina()), discarded(C, determination())]
    );
    assert_eq!(picker(&after(&state, &events)), D);
}

// C40 — Compendium, *Mind Read* S3 ; le contenu n'a pas de carte de deux couleurs.
#[test]
fn mind_read_reads_spells_and_actions_only() {
    let ring = CardId::new(DeedCard::Artifact(Artifact::SapphireRing), 1);
    let snow = spell(Spell::Snowstorm);
    let shield = advanced(AdvancedAction::IceShield);
    let (events, _) = mind(&with_hand(&day(2), B, &[ring, march()]), false);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::HandRevealed { player: B, .. }))
    );
    let (_, state) = mind(&with_hand(&day(2), B, &[ring, snow, shield]), false);
    assert_eq!(
        legal(&state),
        [
            Action::DiscardForRival { card: snow },
            Action::DiscardForRival { card: shield }
        ]
    );
}

// C41 — carte Mind Steal ; Compendium, *Mind Read* S1.
#[test]
fn mind_steal_takes_a_discarded_action() {
    let snow = spell(Spell::Snowstorm);
    let state = with_hand(&with_hand(&night(3), B, &[determination()]), C, &[snow]);
    let (events, state) = mind(&state, true);
    assert!(events.contains(&discarded(B, determination())));
    assert!(events.contains(&discarded(C, snow)));
    assert_eq!(picker(&state), A);
    let steal = Action::StealCard {
        from: B,
        card: determination(),
    };
    assert_eq!(legal(&state), [steal.clone(), Action::DeclineInteraction]);
    let before = state.hand(A).len();
    let taken = act(&state, steal);
    assert_eq!(taken.hand(A).len(), before + 1);
    let gained = *taken.hand(A).last().expect("la carte prise");
    assert_eq!(gained.card(), determination().card());
    // A a déjà une Détermination 1 : la carte prise porte un autre numéro.
    let own = taken
        .hand(A)
        .iter()
        .chain(taken.deck(A))
        .chain(taken.discard_pile(A))
        .filter(|&&card| card == gained)
        .count();
    assert_eq!(own, 1);
    assert!(!taken.discard_pile(B).contains(&determination()));
    assert_eq!(picker(&taken), A);
    let kept = act(&state, Action::DeclineInteraction);
    assert_eq!(kept.hand(A).len(), before);
    assert!(kept.discard_pile(B).contains(&determination()));
    assert!(kept.rival_effect().is_none());
    // Lecture d'esprit ne vole pas.
    let (_, state) = mind(&with_hand(&day(2), B, &[determination()]), false);
    assert!(state.rival_effect().is_none());
}

// --- Flux d'énergie, Vol d'énergie ---

fn peasants(copy: u8) -> UnitCard {
    unit(Unit::Peasants, copy)
}

/// A a des Paysans épuisés.
fn flow_state(players: usize, night_time: bool) -> GameState {
    let state = if night_time {
        night(players)
    } else {
        day(players)
    };
    let own = peasants(1);
    spent(&recruited(&state, A, own), A, own)
}

fn flow(state: &GameState, steal: bool) -> GameState {
    let (events, state) = cast(state, Spell::EnergyFlow, steal, 0);
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::UnitReadied { player: A, .. } | Event::UnitsReadied { player: A, .. }
        )),
        "{events:?}"
    );
    state
}

fn spend(owner: PlayerId, unit: UnitCard) -> Action {
    Action::SpendRivalUnit { owner, unit }
}

// C42 — carte Energy Flow.
#[test]
fn energy_flow_spends_one_unit_per_opponent() {
    let guards = unit(Unit::UtemGuardsmen, 1);
    let foresters = unit(Unit::Foresters, 1);
    let state = recruited(&recruited(&flow_state(3, false), B, guards), B, peasants(2));
    let state = flow(&recruited(&state, C, foresters), false);
    assert_eq!(picker(&state), A);
    assert_eq!(
        legal(&state),
        [
            spend(B, guards),
            spend(B, peasants(2)),
            Action::DeclineInteraction
        ]
    );
    let first = act(&state, spend(B, guards));
    assert!(is_spent(&first, B, guards) && !is_spent(&first, B, peasants(2)));
    assert_eq!(
        legal(&first),
        [spend(C, foresters), Action::DeclineInteraction]
    );
    let declined = act(&state, Action::DeclineInteraction);
    assert_eq!(
        legal(&declined),
        [spend(C, foresters), Action::DeclineInteraction]
    );
    let done = act(&declined, spend(C, foresters));
    assert!(!is_spent(&done, B, guards) && is_spent(&done, C, foresters));
    assert!(done.rival_effect().is_none());
    assert_eq!(picker(&done), A);
}

// C43 — cartes Energy Flow et Energy Steal.
#[test]
fn energy_steal_reaches_level_three() {
    let golems = unit(Unit::IceGolems, 1);
    let guardians = unit(Unit::AltemGuardians, 1);
    let with_units = |state| recruited(&recruited(&state, B, golems), B, guardians);
    let basic = flow(&with_units(flow_state(2, false)), false);
    assert!(basic.rival_effect().is_none());
    let strong = flow(&with_units(flow_state(2, true)), true);
    assert_eq!(
        legal(&strong),
        [spend(B, golems), Action::DeclineInteraction]
    );
}

// C44 — Compendium, *Energy Flow* S2.
#[test]
fn energy_flow_skips_opponents_without_target() {
    let guards = unit(Unit::UtemGuardsmen, 1);
    let foresters = unit(Unit::Foresters, 1);
    // B : épuisée. C : blessée et disponible. D : aucune.
    let state = recruited(&recruited(&flow_state(4, false), B, guards), C, foresters);
    let state = apply(
        spent(&state, B, guards),
        &Event::UnitWounded {
            player: C,
            unit: foresters,
            wounds: 1,
        },
    );
    let state = flow(&state, false);
    assert_eq!(
        legal(&state),
        [spend(C, foresters), Action::DeclineInteraction]
    );
    let state = act(&state, spend(C, foresters));
    assert!(state.rival_effect().is_none());
}

// --- Après l'annonce de la fin de la manche ---

// L1 — Compendium, *End of Round* S2.
#[test]
fn mana_meltdown_after_the_announcement() {
    let state = armed(&announced(&day(2), B), Spell::ManaMeltdown);
    assert!(casts(&state, Spell::ManaMeltdown, false, 0).is_empty());
    assert!(legal(&state).iter().any(|action| matches!(
        action,
        Action::PlayCard { card, play: CardPlay::Sideways(_) } if *card == spell(Spell::ManaMeltdown)
    )));
    let red = BasicColor::Red;
    let state = crystals(&crystals(&announced(&night(2), B), A, &[red]), B, &[red]);
    let (_, state) = cast(&state, Spell::ManaMeltdown, true, option_of(red));
    assert_eq!(wounds(&state, B), 0);
    // Le premier paiement dépense le cristal ou le jeton : les Blessures du lanceur suivent.
    assert!(state.inventory(A).crystals(red) >= 2);
}

// L2 — Compendium, *End of Round* S2.
#[test]
fn mana_curse_after_the_announcement_wounds_nobody() {
    let state = announced(&source(&night(3), &[BLUE; 5]), C);
    let (_, state) = cast(&state, Spell::ManaClaim, true, 0);
    assert!(state.curses(B).is_empty());
    let state = two_blues(&pass(&state));
    assert_eq!(picker(&state), B);
    let (events, _) = strong_with(&state, stamina(), BLUE);
    assert!(given_wounds(&events).is_empty());
}

// L3 — Compendium, *End of Round* S2.
#[test]
fn mind_and_energy_spells_after_the_announcement() {
    let state = announced(&with_hand(&day(2), B, &[stamina()]), B);
    let (events, state) = mind(&state, false);
    assert!(events.contains(&Event::CrystalGained {
        player: A,
        color: BLUE_CRYSTAL,
    }));
    assert_eq!(state.hand(B), [stamina()]);
    assert!(state.rival_effect().is_none());
    let state = recruited(&flow_state(2, false), B, peasants(2));
    let state = flow(&announced(&state, B), false);
    assert!(state.rival_effect().is_none());
    assert!(!is_spent(&state, A, peasants(1)));
}

// L9 — carte Mind Read.
#[test]
fn mind_read_skips_an_empty_hand() {
    let (events, state) = mind(&with_hand(&day(2), B, &[]), false);
    assert!(!events.iter().any(|event| matches!(
        event,
        Event::HandRevealed { .. } | Event::CardDiscardedByOther { .. }
    )));
    assert!(state.shown_hands().is_empty());
    assert_eq!(picker(&state), A);
}

// L10 — spec 057 : sans unité à rendre disponible, Flux d'énergie ne se lance pas.
#[test]
fn energy_flow_needs_a_spent_unit() {
    let state = recruited(&recruited(&day(2), A, peasants(1)), B, peasants(2));
    let state = armed(&state, Spell::EnergyFlow);
    assert!(casts(&state, Spell::EnergyFlow, false, 0).is_empty());
}

// L12 — spec #206 : la réponse passe avant la suite du combat.
#[test]
fn pending_answer_comes_before_the_fight() {
    let plain = arcanum_core::Hex::new(1, 0);
    let state = placed(&placed(&day(3), B, plain), A, plain);
    let state = act(&state, Action::AttackPlayer { defender: B });
    let state = with_hand(&state, C, &[stamina(), determination()]);
    let state = apply(
        state,
        &Event::RivalEffectStarted {
            effect: RivalEffect {
                caster: A,
                spell: spell(Spell::MindRead),
                stage: RivalStage::Discards {
                    color: BLUE_CRYSTAL,
                    victims: vec![C],
                    discarded: Vec::new(),
                    steal: false,
                },
            },
        },
    );
    assert_eq!(picker(&state), C);
    assert_eq!(legal(&state).len(), 2);
    let state = act(&state, legal(&state)[0].clone());
    assert_eq!(picker(&state), B);
    assert!(legal(&state).contains(&Action::AttendDuel { full: true }));
}

// L13 — un sort lancé depuis l'offre par Don pour la magie.
#[test]
fn mind_read_cast_from_the_offer_reads_minds_too() {
    let talent = advanced(AdvancedAction::MagicTalent);
    let white = basic(BasicAction::Promise, 1);
    let state = with_hand(&day(2), A, &[talent, white]);
    let state = with_hand(&state, B, &[stamina(), march()]);
    let card = CommonCard::Deed(spell(Spell::MindRead));
    let mut state = tokens(&state, A, &[BLUE, WHITE]);
    // La pioche de sorts passe dans l'offre jusqu'à Lecture d'esprit.
    while !state.offer(Offer::Spells).contains(&card) {
        let card = state.common_deck(CommonDeck::Spells)[0];
        state = apply(
            state,
            &Event::OfferCardDealt {
                offer: Offer::Spells,
                card,
            },
        );
    }
    let talent_play = plays(&state, talent, false)
        .into_iter()
        .chain(plays(&state, talent, true))
        .find(|action| {
            events_of(&state, action)
                .iter()
                .any(|event| matches!(event, Event::CardDiscarded { card, .. } if *card == white))
        })
        .expect("Don pour la magie");
    let state = act(&state, talent_play);
    let offered = legal(&state)
        .into_iter()
        .find(|action| {
            matches!(
                action,
                Action::PlayCard {
                    card,
                    play: CardPlay::Cast {
                        option: 1,
                        from_offer: true,
                        ..
                    },
                } if *card == spell(Spell::MindRead)
            )
        })
        .unwrap_or_else(|| panic!("depuis l'offre : {:?}", legal(&state)));
    let events = events_of(&state, &offered);
    assert!(events.contains(&discarded(B, stamina())), "{events:?}");
}

// Le dé gardé se vise : la couleur de la Malédiction est celle du dé.
#[test]
fn mana_curse_takes_the_color_of_the_kept_die() {
    let state = source(&night(2), &[GREEN, BLUE, GOLD, BLACK, GOLD]);
    let state = armed(&state, Spell::ManaClaim);
    let green = casts(&state, Spell::ManaClaim, true, 0)
        .into_iter()
        .find(|action| {
            matches!(
                action,
                Action::PlayCard {
                    play: CardPlay::Cast {
                        targets: CastTargets { die: Some(0), .. },
                        ..
                    },
                    ..
                }
            )
        })
        .expect("le dé vert");
    let state = act(&state, green);
    assert_eq!(state.curses(B)[0].color, BasicColor::Green);
}
