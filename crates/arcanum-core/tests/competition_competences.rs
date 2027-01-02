//! Scénarios de la spec #206 : mise en place avec interactions, et les quatre compétences contre les
//! autres joueurs. Tests à état posé (`rivaux/mod.rs`).

use arcanum_core::{
    Action, AdvancedAction, Attendance, BasicAction, BasicColor, CommonDeck, Enemy, EnemyToken,
    Event, GameConfig, GameState, Hero, Hex, ManaColor, ManaPayment, MoveCost, Offer, PlayerId,
    PolarSource, RivalSource, RuinToken, Scenario, Site, Skill, SkillState, SkillTarget,
    SpaceContent, Spell, Suffered, SufferedKind, Terrain, TurnFact, Unit, WoundPile, apply,
    legal_actions, move_cost, view,
};

mod rivaux;

use rivaux::*;

/// Les options du Rituel de souffrance : une ou deux Blessures à la pile, puis une à un héros, seule
/// ou avec une autre à la pile.
const THROW_ONE: u8 = 0;
const THROW_TWO: u8 = 1;
const GIVE: u8 = 2;
const GIVE_AND_THROW: u8 = 3;

fn ritual(option: u8, to: Option<PlayerId>) -> Action {
    use_skill(Skill::HealingRitual, option, to.map(SkillTarget::Player))
}

fn with_wounds(state: &GameState, player: PlayerId, count: u16) -> GameState {
    let hand: Vec<_> = (1..=count).map(wound).collect();
    let mut cards = hand;
    cards.push(basic(BasicAction::March, 1));
    with_hand(state, player, &cards)
}

/// A avec le Rituel et `count` Blessures ; B à `b` cases, C à `c`.
fn ritual_state(count: u16, b: i32, c: i32) -> GameState {
    let state = owning(&day(3), A, Skill::HealingRitual);
    let state = placed(&state, B, Hex::new(b, 0));
    let state = placed(&state, C, Hex::new(0, -c));
    with_wounds(&state, A, count)
}

fn frozen_choices(state: &GameState) -> Vec<BasicColor> {
    legal(state)
        .into_iter()
        .filter_map(|action| match action {
            Action::TakeFrozenCrystal { color } => Some(color),
            _ => None,
        })
        .collect()
}

fn can_end_turn(state: &GameState) -> bool {
    legal(state)
        .iter()
        .any(|action| matches!(action, Action::EndTurn { .. }))
}

/// Les paiements de `card` renforcée.
fn payments(state: &GameState, card: arcanum_core::CardId) -> Vec<ManaPayment> {
    plays(state, card, true)
        .into_iter()
        .filter_map(|action| match action {
            Action::PlayCard {
                play: arcanum_core::CardPlay::Strong { mana, .. },
                ..
            } => Some(mana),
            _ => None,
        })
        .collect()
}

fn pays_by_die(state: &GameState, card: arcanum_core::CardId) -> bool {
    payments(state, card)
        .iter()
        .any(|mana| matches!(mana, ManaPayment::Die(_)))
}

fn cost(state: &GameState, player: PlayerId, terrain: Terrain) -> Option<u8> {
    state.move_rules(player).terrain_cost(terrain)
}

fn city_cost(state: &GameState, player: PlayerId) -> MoveCost {
    let space = SpaceContent {
        terrain: Terrain::Plains,
        feature: Some(arcanum_core::Feature::Site(Site::City(BasicColor::Green))),
    };
    move_cost(space, state.move_rules(player))
}

// --- Mise en place ---

// C1 — MKUE p. 3, *Pile of Skill tokens*.
#[test]
fn competitive_piles_hold_the_competitive_skill() {
    let own = [
        Skill::HealingRitual,
        Skill::PrayerOfWeather,
        Skill::SourceFreeze,
        Skill::ManaExploit,
    ];
    for players in 2..=4 {
        let state = set_up(blitz(), players);
        for (player, skill) in [A, B, C, D].into_iter().zip(own).take(players) {
            let pile = state.skill_pile(player);
            assert_eq!(pile.len(), 10, "{player:?} à {players}");
            assert!(pile.contains(&skill), "{player:?} à {players}");
            assert!(
                pile.iter().all(|skill| !skill.definition().cooperative),
                "{player:?} à {players}"
            );
        }
    }
}

fn spell_count(state: &GameState) -> usize {
    state.common_deck(CommonDeck::Spells).len() + state.offer(Offer::Spells).len()
}

// C2 — MKUE p. 16, *No Interactive Skills*, *No Interactive Spells*.
#[test]
fn without_interactions_nine_skills_and_sixteen_spells() {
    for scenario in [
        Scenario::first_reconnaissance(),
        Scenario::blitz_conquest(),
        Scenario::full_conquest(),
    ] {
        let state = set_up(scenario, 3);
        for player in [A, B, C] {
            assert_eq!(state.skill_pile(player).len(), 9);
        }
        assert_eq!(spell_count(&state), 16);
        assert!(!state.interactions());
    }
}

// C3 — MKUE p. 18, 19.
#[test]
fn competitive_scenarios_shuffle_all_spells() {
    for scenario in [
        Scenario::first_reconnaissance(),
        Scenario::blitz_conquest(),
        Scenario::full_conquest(),
    ] {
        let state = set_up(scenario.with_interactions(), 2);
        assert_eq!(spell_count(&state), 20);
        assert!(state.interactions());
    }
}

// C4 — MKUE p. 15, 20.
#[test]
fn solo_and_cooperation_have_no_competitive_skill() {
    let no_competitive =
        |skills: &[Skill]| skills.iter().all(|skill| !skill.definition().competitive);
    for scenario in [Scenario::first_reconnaissance(), Scenario::solo_conquest()] {
        let plain = set_up(scenario, 1);
        let with = set_up(scenario.with_interactions(), 1);
        assert_eq!(plain.skill_pile(A), with.skill_pile(A));
        assert_eq!(plain.skill_pile(A).len(), 10);
        assert!(no_competitive(plain.skill_pile(A)));
        assert_eq!(spell_count(&plain), spell_count(&with));
        let dummy = plain.dummy().expect("un fantôme");
        assert_eq!(dummy.skills().len(), 10);
        assert!(no_competitive(dummy.skills()));
        assert!(!with.interactions());
    }
    for scenario in [Scenario::full_cooperation(), Scenario::blitz_cooperation()] {
        let state = set_up(scenario.with_interactions(), 2);
        for player in [A, B] {
            assert_eq!(state.skill_pile(player).len(), 10);
            assert!(no_competitive(state.skill_pile(player)));
        }
        assert_eq!(spell_count(&state), 16);
        assert!(!state.interactions());
    }
}

// Interactions avec l'existant : une sauvegarde d'avant l'option.
#[test]
fn interactions_option_defaults() {
    let with = Scenario::blitz_conquest().with_interactions();
    let saved = ron::to_string(&with).expect("sérialisé");
    assert!(saved.contains("interactions:true"));
    let old = saved.replace(",interactions:true", "");
    let loaded: Scenario = ron::from_str(&old).expect("relu sans le champ");
    assert_eq!(loaded, Scenario::blitz_conquest());
    assert!(!loaded.interactions());
}

// --- Rituel de souffrance ---

// C5 — Compendium, *Healing Ritual*.
#[test]
fn healing_ritual_gives_a_wound_to_the_closest_hero() {
    let state = ritual_state(2, 2, 4);
    let given = ritual(GIVE_AND_THROW, Some(B));
    assert!(legal(&state).contains(&given), "{:?}", legal(&state));
    assert!(!legal(&state).contains(&ritual(GIVE_AND_THROW, Some(C))));
    let events = events_of(&state, &given);
    let thrown = Event::WoundThrownAway {
        player: A,
        from: WoundPile::Hand,
    };
    assert_eq!(events.iter().filter(|event| **event == thrown).count(), 2);
    assert_eq!(
        given_wounds(&events),
        [Event::WoundGiven {
            from: A,
            to: B,
            source: RivalSource::Skill(Skill::HealingRitual),
            payment: None,
        }]
    );
    let after = after(&state, &events);
    assert_eq!(wounds(&after, A), 0);
    assert_eq!(wounds(&after, B), 1);
    assert_eq!(wounds(&after, C), 0);
    assert_eq!(
        skill_state(&after, A, Skill::HealingRitual),
        Some(SkillState::Flipped)
    );
    assert!(after.center_advantages(A).is_empty());
    assert!(
        view(&after, A)
            .turn_facts
            .contains(&TurnFact::WoundGiven { player: B })
    );
}

// C6 — Compendium, *Healing Ritual* : à égalité, le choix du propriétaire.
#[test]
fn healing_ritual_tie_lets_the_owner_choose() {
    let state = ritual_state(1, 3, 3);
    let gifts: Vec<Action> = skill_uses(&state, Skill::HealingRitual)
        .into_iter()
        .filter(|action| {
            matches!(
                action,
                Action::UseSkill {
                    target: Some(_),
                    ..
                }
            )
        })
        .collect();
    assert_eq!(gifts, [ritual(GIVE, Some(B)), ritual(GIVE, Some(C))]);
}

// C7 — Compendium, *Healing Ritual* A3.
#[test]
fn healing_ritual_single_wound_goes_to_pile_or_hero() {
    let state = ritual_state(1, 1, 4);
    assert_eq!(
        skill_uses(&state, Skill::HealingRitual),
        [ritual(THROW_ONE, None), ritual(GIVE, Some(B))]
    );
    let thrown = act(&state, ritual(THROW_ONE, None));
    assert_eq!((wounds(&thrown, A), wounds(&thrown, B)), (0, 0));
    let given = act(&state, ritual(GIVE, Some(B)));
    assert_eq!((wounds(&given, A), wounds(&given, B)), (0, 1));
}

/// `player` face à des Orques maraudeurs, au début du combat.
fn in_combat(state: &GameState, player: PlayerId) -> GameState {
    let hex = Hex::new(3, 0);
    let token = EnemyToken::new(Enemy::Prowlers, 1);
    after(
        state,
        &[
            Event::EnemyTokenPlaced { token, hex },
            Event::CombatStarted {
                player,
                enemies: vec![(hex, token)],
            },
        ],
    )
}

// C8 — carte Healing Ritual : hors combat, avec une Blessure en main.
#[test]
fn healing_ritual_needs_a_wound_outside_combat() {
    assert!(skill_uses(&ritual_state(0, 1, 2), Skill::HealingRitual).is_empty());
    let state = ritual_state(2, 1, 2);
    assert!(!skill_uses(&state, Skill::HealingRitual).is_empty());
    assert!(skill_uses(&in_combat(&state, A), Skill::HealingRitual).is_empty());
}

// --- Source gelée ---

/// Source gelée posée par A, au tour de B, tous les dés bleus.
fn frozen_for_b() -> GameState {
    let state = pass(&using(&day(2), Skill::SourceFreeze, None));
    assert_eq!(picker(&state), B);
    source(&state, &[BLUE; 5])
}

// C9 — Compendium, *Source Freeze* S1.
#[test]
fn source_freeze_blocks_only_the_usual_die() {
    let stamina = basic(BasicAction::Stamina, 1);
    let draw = basic(BasicAction::ManaDraw, 1);
    let state = with_hand(&frozen_for_b(), B, &[stamina, draw]);
    let state = crystals(&tokens(&state, B, &[BLUE]), B, &[BasicColor::Blue]);
    assert!(!pays_by_die(&state, stamina));
    assert_eq!(
        payments(&state, stamina),
        [ManaPayment::Crystal, ManaPayment::Token]
    );
    assert_eq!(view(&state, B).dice_limit, 0);
    let draw = plays(&state, draw, false).remove(0);
    let state = act(&state, draw);
    assert!(pays_by_die(&state, stamina));
}

// C10 — carte Source Freeze.
#[test]
fn source_freeze_does_not_block_its_owner() {
    let stamina = basic(BasicAction::Stamina, 1);
    let state = using(&day(2), Skill::SourceFreeze, None);
    let state = with_hand(&source(&state, &[BLUE; 5]), A, &[stamina, wound(1)]);
    assert!(pays_by_die(&state, stamina));
    let state = until(&state, A);
    let state = with_hand(&source(&state, &[BLUE; 5]), A, &[stamina]);
    assert!(pays_by_die(&state, stamina));
}

/// Le tour suivant de A, la Source `dice`, sa Source gelée en place.
fn thawing(dice: &[ManaColor]) -> GameState {
    let state = until(&using(&day(2), Skill::SourceFreeze, None), A);
    assert_eq!(
        skill_state(&state, A, Skill::SourceFreeze),
        Some(SkillState::InCenter)
    );
    source(&state, dice)
}

// Issue #533 — Compendium, *Turn Start* S1, II, et *End of Round* S1 : la compétence revient avant
// l'annonce ; sans carte, le cristal d'abord, puis l'annonce, rien d'autre.
#[test]
fn without_cards_the_frozen_crystal_comes_before_the_announcement() {
    let state = with_hand(&thawing(&[BLUE, GOLD, BLACK, GOLD, GOLD]), A, &[]);
    let deck = state.deck(A).to_vec();
    let state = deck.into_iter().fold(state, |state, card| {
        let drawn = apply(state, &Event::CardDrawn { player: A, card });
        apply(drawn, &Event::CardDiscarded { player: A, card })
    });
    let state = owning(&state, A, Skill::MotivationArythea);
    let crystal = Action::TakeFrozenCrystal {
        color: BasicColor::Blue,
    };
    assert_eq!(legal(&state), std::slice::from_ref(&crystal));
    let state = act(&state, crystal);
    assert_eq!(legal(&state), [Action::AnnounceEndOfRound]);
}

// C11 — Compendium, *Source Freeze* : l'or et le noir ne comptent pas.
#[test]
fn source_freeze_gives_a_crystal_shown_in_the_source() {
    let dice = [BLUE, GOLD, BLACK, GOLD, GOLD];
    let state = thawing(&dice);
    assert_eq!(frozen_choices(&state), [BasicColor::Blue]);
    let events = events_of(
        &state,
        &Action::TakeFrozenCrystal {
            color: BasicColor::Blue,
        },
    );
    assert_eq!(
        events,
        [
            Event::CrystalGained {
                player: A,
                color: BasicColor::Blue,
            },
            Event::CenterSkillReturned {
                player: A,
                skill: Skill::SourceFreeze,
            },
        ]
    );
    let state = after(&state, &events);
    assert_eq!(state.source(), dice);
    assert_eq!(state.inventory(A).crystals(BasicColor::Blue), 1);
    assert_eq!(
        skill_state(&state, A, Skill::SourceFreeze),
        Some(SkillState::Flipped)
    );
    let state = pass(&state);
    assert_eq!(view(&state, B).dice_limit, 1);
}

// C12 — Compendium, *Source Freeze* S3.
#[test]
fn source_freeze_crystal_follows_the_current_source() {
    let storm = advanced(AdvancedAction::ManaStorm);
    let state = with_hand(&thawing(&[BLUE, GOLD, GOLD, GOLD, GOLD]), A, &[storm]);
    let storm = plays(&state, storm, false).remove(0);
    let mut seen = Vec::new();
    for seed in 0..8 {
        let state = after(&state, &events_seeded(&state, &storm, seed));
        let expected: Vec<BasicColor> = state
            .source()
            .iter()
            .filter_map(|die| match die {
                ManaColor::Basic(color) => Some(*color),
                _ => None,
            })
            .collect();
        assert_eq!(frozen_choices(&state), expected);
        seen.extend(expected);
    }
    assert!(seen.iter().any(|&color| color != BasicColor::Blue));
}

// C13 — carte Source Freeze.
#[test]
fn turn_cannot_end_before_taking_the_frozen_crystal() {
    let march = basic(BasicAction::March, 1);
    let state = with_hand(&thawing(&[GREEN, GOLD, GOLD, GOLD, GOLD]), A, &[march]);
    let state = act(&state, plays(&state, march, false).remove(0));
    assert!(!can_end_turn(&state));
    let state = source(&state, &[BLACK, GOLD, GOLD, GOLD, GOLD]);
    assert!(can_end_turn(&state));
    let (events, state) = pass_events(&state);
    assert!(events.contains(&Event::CenterSkillReturned {
        player: A,
        skill: Skill::SourceFreeze,
    }));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::CrystalGained { player: A, .. }))
    );
    assert_eq!(view(&state, B).dice_limit, 1);
}

// C14 — MKUE p. 5, 1.b : un cristal en trop devient un jeton.
#[test]
fn source_freeze_full_inventory_gives_a_token() {
    let state = crystals(
        &thawing(&[BLUE, GOLD, GOLD, GOLD, GOLD]),
        A,
        &[BasicColor::Blue; 3],
    );
    let state = act(
        &state,
        Action::TakeFrozenCrystal {
            color: BasicColor::Blue,
        },
    );
    assert_eq!(state.inventory(A).crystals(BasicColor::Blue), 3);
    assert_eq!(state.mana_tokens(A), [BLUE]);
}

// --- Danse de la pluie ---

fn dancing(state: &GameState) -> GameState {
    using(state, Skill::PrayerOfWeather, None)
}

// C15 — carte Prayer of Weather ; Compendium, *Prayer of Weather* S1 (cité).
#[test]
fn prayer_of_weather_reduces_terrain_for_its_owner() {
    let state = dancing(&day(2));
    assert_eq!(cost(&state, A, Terrain::Hills), Some(1));
    assert_eq!(cost(&state, A, Terrain::Swamp), Some(3));
    assert_eq!(cost(&state, A, Terrain::Plains), Some(1));
    assert_eq!(city_cost(&state, A), MoveCost::Fortified(1));
}

// C16 — Compendium, *Prayer of Weather* S1.
#[test]
fn prayer_of_weather_raises_terrain_for_others() {
    let state = pass(&dancing(&day(2)));
    assert_eq!(cost(&state, B, Terrain::Plains), Some(3));
    assert_eq!(cost(&state, B, Terrain::Swamp), Some(5));
    assert_eq!(cost(&state, B, Terrain::Lake), None);
    assert_eq!(city_cost(&state, B), MoveCost::Fortified(3));
    // Le coût payé est le coût montré.
    assert_eq!(cost(&state, A, Terrain::Plains), Some(2));
}

// C17 — Compendium, *Prayer of Weather* S2.
#[test]
fn prayer_of_weather_applies_after_other_changes() {
    let state = pass(&dancing(&day(2)));
    let state = owning(&state, B, Skill::CalmingTheWeather);
    let state = apply(
        state,
        &Event::SkillUsed {
            player: B,
            skill: Skill::CalmingTheWeather,
            option: 0,
            effect: arcanum_core::Effect::CalmWeather,
        },
    );
    assert_eq!(cost(&state, B, Terrain::Plains), Some(2));
}

/// Les vols de la compétence Vol et les explorations permis avec 2 points de déplacement.
fn flights_and_explorations(state: &GameState, player: PlayerId) -> Vec<Action> {
    let state = owning(state, player, Skill::Flight);
    let mut actions = Vec::new();
    let hexes: Vec<Hex> = state
        .map()
        .tiles()
        .flat_map(|(position, _)| position.hexes())
        .collect();
    for hex in hexes {
        let mut state = placed(&state, player, hex);
        let marches = [basic(BasicAction::March, 1), basic(BasicAction::March, 2)];
        state = with_hand(&state, player, &marches);
        state = act(&state, plays(&state, marches[0], false).remove(0));
        actions.extend(legal_actions(&state, player).into_iter().filter(|action| {
            matches!(
                action,
                Action::Explore { .. }
                    | Action::UseSkill {
                        skill: Skill::Flight,
                        ..
                    }
            )
        }));
    }
    assert!(actions.iter().any(|a| matches!(a, Action::Explore { .. })));
    assert!(actions.iter().any(|a| matches!(a, Action::UseSkill { .. })));
    actions
}

// C18 — Compendium, *Prayer of Weather* S1.
#[test]
fn prayer_of_weather_ignores_flight_and_exploration() {
    let plain = day(2);
    let dancing = dancing(&plain);
    assert_eq!(
        flights_and_explorations(&plain, A),
        flights_and_explorations(&dancing, A)
    );
    assert_eq!(
        flights_and_explorations(&pass(&plain), B),
        flights_and_explorations(&pass(&dancing), B)
    );
}

// C19 — carte Prayer of Weather.
#[test]
fn prayer_of_weather_ends_at_owner_next_turn() {
    let state = dancing(&day(2));
    assert_eq!(
        skill_state(&state, A, Skill::PrayerOfWeather),
        Some(SkillState::InCenter)
    );
    let state = until(&state, A);
    assert_eq!(
        skill_state(&state, A, Skill::PrayerOfWeather),
        Some(SkillState::Flipped)
    );
    for player in [A, B] {
        assert_eq!(cost(&state, player, Terrain::Plains), Some(2));
        assert_eq!(city_cost(&state, player), MoveCost::Fortified(2));
    }
}

// --- Mana imposé ---

// C20 — carte Mana Exploit.
#[test]
fn mana_exploit_gives_a_token_of_any_color_but_gold() {
    let state = owning(&day(2), A, Skill::ManaExploit);
    let colors: Vec<ManaColor> = skill_uses(&state, Skill::ManaExploit)
        .into_iter()
        .filter_map(|action| match action {
            Action::UseSkill {
                target: Some(SkillTarget::Color(color)),
                ..
            } => Some(color),
            _ => None,
        })
        .collect();
    assert_eq!(colors.len(), 5);
    assert!(colors.contains(&BLACK) && !colors.contains(&GOLD));
    let state = exploiting(&day(2), RED);
    assert_eq!(state.mana_tokens(A), [RED]);
    assert_eq!(
        skill_state(&state, A, Skill::ManaExploit),
        Some(SkillState::InCenter)
    );
}

/// Mana imposé `color` posé par A, au tour de B.
fn exploited_b(color: ManaColor) -> GameState {
    let state = pass(&exploiting(&day(2), color));
    assert_eq!(picker(&state), B);
    state
}

fn stamina() -> arcanum_core::CardId {
    basic(BasicAction::Stamina, 1)
}

// C21 — carte Mana Exploit ; la Blessure est là avant l'effet.
#[test]
fn mana_exploit_wounds_for_another_color() {
    let in_need = advanced(AdvancedAction::InNeed);
    let threaten = basic(BasicAction::Threaten, 1);
    let state = with_hand(&exploited_b(RED), B, &[stamina(), threaten, in_need]);
    assert_eq!(state.payment_wounds(B, BLUE), 1);
    assert_eq!(state.payment_wounds(B, RED), 0);
    assert_eq!(state.payment_wounds(A, BLUE), 0);
    let (events, blue) = strong_with(&state, stamina(), BLUE);
    assert_eq!(given_wounds(&events), [exploit_wound(B, BLUE)]);
    let wounded = events
        .iter()
        .position(|e| matches!(e, Event::WoundGiven { .. }));
    let played = events
        .iter()
        .position(|e| matches!(e, Event::CardPlayed { .. }));
    assert!(wounded < played);
    assert_eq!(wounds(&blue, B), 1);
    assert_eq!(blue.payment_wounds(B, BLUE), 0);
    let (events, red) = strong_with(&state, threaten, RED);
    assert!(given_wounds(&events).is_empty());
    assert_eq!(wounds(&red, B), 0);
    // Besoin d'aide compte la Blessure de son propre paiement : 5 + 2.
    let (_, need) = strong_with(&state, in_need, GREEN);
    assert_eq!(need.influence_points(B), 7);
}

// C22 — carte Mana Exploit : une par couleur.
#[test]
fn mana_exploit_wounds_once_per_color() {
    let determination = basic(BasicAction::Stamina, 2);
    let march = basic(BasicAction::March, 1);
    let state = with_hand(&exploited_b(RED), B, &[stamina(), determination, march]);
    let (first, state) = strong_with(&state, stamina(), BLUE);
    let (second, state) = strong_with(&state, determination, BLUE);
    let (third, state) = strong_with(&state, march, GREEN);
    assert_eq!(given_wounds(&first), [exploit_wound(B, BLUE)]);
    assert!(given_wounds(&second).is_empty());
    assert_eq!(given_wounds(&third), [exploit_wound(B, GREEN)]);
    assert_eq!(wounds(&state, B), 2);
    // Ses propres paiements : dans les faits de son tour, pas dans les effets subis.
    assert!(state.suffered(B).is_empty());
    let taken = view(&state, B)
        .turn_facts
        .iter()
        .filter(|fact| matches!(fact, TurnFact::WoundsTaken { .. }))
        .count();
    assert_eq!(taken, 2);
}

// C23 — Compendium, *Polarization* S3.
#[test]
fn mana_exploit_reads_the_final_color() {
    let threaten = basic(BasicAction::Threaten, 1);
    let hand = [stamina(), threaten];
    let state = with_hand(&exploited_b(RED), B, &hand);
    let (events, _) = strong_with(&state, threaten, GOLD);
    assert!(given_wounds(&events).is_empty());
    let (events, _) = strong_with(&state, stamina(), GOLD);
    assert_eq!(given_wounds(&events), [exploit_wound(B, BLUE)]);
    let state = owning(&state, B, Skill::Polarization);
    for (card, from, expected) in [
        (threaten, BLUE, vec![]),
        (stamina(), RED, vec![exploit_wound(B, BLUE)]),
    ] {
        let state = tokens(&state, B, &[from]);
        let polarized = ManaPayment::Polarized {
            from,
            source: PolarSource::Token,
        };
        let events = events_of(&state, &strong_paid(&state, card, polarized));
        assert_eq!(given_wounds(&events), expected, "{card:?}");
    }
}

// C24 — le noir est une couleur comme une autre.
#[test]
fn mana_exploit_counts_black() {
    let state = pass(&exploiting(&night(2), RED));
    let (events, state) = cast(&state, Spell::SpaceBending, true, 0);
    assert_eq!(
        given_wounds(&events),
        [exploit_wound(B, BLUE), exploit_wound(B, BLACK)]
    );
    assert_eq!(wounds(&state, B), 2);
}

// C25 — carte Mana Exploit : les autres joueurs seulement.
#[test]
fn mana_exploit_spares_its_owner() {
    let state = with_hand(&exploiting(&day(2), RED), A, &[stamina()]);
    let (events, _) = strong_with(&state, stamina(), BLUE);
    assert!(given_wounds(&events).is_empty());
}

// C26 — spec #206, « Utiliser un mana ».
#[test]
fn mana_exploit_covers_every_payment() {
    let state = tokens(&exploited_b(RED), B, &[BLUE, BLUE, BLUE, GREEN]);
    let one = |state: &GameState, action: &Action, color: ManaColor| {
        assert_eq!(
            given_wounds(&events_of(state, action)),
            [exploit_wound(B, color)],
            "{action:?}"
        );
    };
    // Une unité.
    let herbalists = unit(Unit::Herbalists, 1);
    let healing = with_hand(&recruited(&state, B, herbalists), B, &[wound(1), stamina()]);
    let activation = legal(&healing)
        .into_iter()
        .find(|action| {
            matches!(action, Action::ActivateUnit { unit, ability: 0, .. } if *unit == herbalists)
        })
        .expect("les Herboristes s'activent");
    one(&healing, &activation, GREEN);
    // Une offrande : trois manas de la même couleur, une Blessure.
    let altar = Hex::new(1, 0);
    let state = placed(&state, B, altar);
    let mut offering = with_hand(&state, B, &[stamina()]);
    // Les jetons de la pile se posent l'un sur l'autre jusqu'à l'autel bleu.
    while offering.ruins().get(&altar).map(|placed| placed.token) != Some(RuinToken::BlueAltar) {
        let token = offering.ruin_pile()[0];
        offering = apply(
            offering,
            &Event::RuinTokenPlaced {
                token,
                hex: altar,
                face_up: true,
            },
        );
    }
    let tribute = legal(&offering)
        .into_iter()
        .find(|action| matches!(action, Action::PayAltarTribute { .. }));
    if let Some(tribute) = tribute {
        one(&offering, &tribute, BLUE);
    } else {
        panic!("l'offrande est possible : {:?}", legal(&offering));
    }
}

// C26 — suite : un sort acheté.
#[test]
fn mana_exploit_covers_a_bought_spell() {
    let state = tokens(&exploited_b(RED), B, &[BLUE, GREEN, WHITE]);
    let state = after(
        &state,
        &[
            Event::InteractionStarted {
                player: B,
                site: Site::MageTower,
                bonus: 0,
                city_shields: 0,
            },
            Event::SkillGained {
                player: B,
                skill: Skill::ColdSwordsmanship,
            },
            Event::SkillUsed {
                player: B,
                skill: Skill::ColdSwordsmanship,
                option: 0,
                effect: arcanum_core::Effect::Influence(9),
            },
        ],
    );
    let bought = legal(&state)
        .into_iter()
        .find_map(|action| match &action {
            Action::BuySpell { card, .. } => {
                let color = card.card().definition()?.color;
                (color != BasicColor::Red).then_some((action, color))
            }
            _ => None,
        })
        .expect("un sort à acheter");
    assert_eq!(
        given_wounds(&events_of(&state, &bought.0)),
        [exploit_wound(B, ManaColor::Basic(bought.1))]
    );
}

/// Une Blessure du Rituel de souffrance de A à `to`.
fn ritual_wound(to: PlayerId) -> Event {
    Event::WoundGiven {
        from: A,
        to,
        source: RivalSource::Skill(Skill::HealingRitual),
        payment: None,
    }
}

// C27 — MKUE p. 9, 5.c.
#[test]
fn mana_exploit_wound_counts_for_knock_out() {
    let swiftness = basic(BasicAction::Swiftness, 1);
    let state = with_hand(&exploited_b(RED), B, &[swiftness, stamina()]);
    let state = in_combat(&state, B);
    let state = after(&state, &vec![ritual_wound(B); 4]);
    assert!(!state.combat(B).expect("combat").knocked_out);
    let (events, state) = strong_with(&state, swiftness, WHITE);
    assert_eq!(given_wounds(&events), [exploit_wound(B, WHITE)]);
    assert!(events.contains(&Event::KnockedOut {
        player: B,
        cards: vec![stamina()],
    }));
    assert!(state.combat(B).expect("combat").knocked_out);
    assert_eq!(wounds(&state, B), 5);
    assert_eq!(state.hand(B).len(), 5);
}

// --- Durée, tours et combats ---

// C45 — Compendium, *Skill Tokens* S1, S4 ; *Time Bending* S14.
#[test]
fn competitive_center_skills_return_on_time() {
    let returned = Event::CenterSkillReturned {
        player: A,
        skill: Skill::ManaExploit,
    };
    let frozen = Event::CenterSkillReturned {
        player: A,
        skill: Skill::SourceFreeze,
    };
    let placed = using(&exploiting(&day(2), RED), Skill::SourceFreeze, None);
    // Au début du tour suivant ; Source gelée attend le cristal.
    let (events, at_b) = pass_events(&placed);
    assert!(!events.contains(&returned) && !events.contains(&frozen));
    let (events, state) = pass_events(&at_b);
    let started = events
        .iter()
        .position(|e| matches!(e, Event::TurnStarted { player: A, .. }))
        .expect("le tour de A");
    let back = events.iter().position(|event| *event == returned);
    assert!(back.is_some_and(|back| back < started));
    assert!(!events.contains(&frozen));
    assert_eq!(
        skill_state(&state, A, Skill::ManaExploit),
        Some(SkillState::Flipped)
    );
    // Tour passé : les deux.
    let skipped = apply(at_b, &Event::RoundOrderTokenFlipped { player: A });
    let (events, _) = pass_events(&skipped);
    assert!(events.contains(&returned) && events.contains(&frozen));
    // Tour supplémentaire.
    let (_, bending) = cast(&exploiting(&night(2), RED), Spell::SpaceBending, true, 0);
    let (events, state) = pass_events(&bending);
    assert!(events.contains(&Event::ExtraTurnStarted { player: A }));
    assert!(events.contains(&returned));
    assert_eq!(picker(&state), A);
    // Fin de la manche.
    let state = after(
        &placed,
        &[
            Event::RoundEnded { round: 1 },
            Event::RoundStarted {
                round: 2,
                time_of_day: arcanum_core::TimeOfDay::Night,
            },
        ],
    );
    assert!(state.center_advantages(A).is_empty());
    assert_eq!(
        skill_state(&state, A, Skill::SourceFreeze),
        Some(SkillState::Ready)
    );
    assert_eq!(view(&state, B).dice_limit, 1);
}

/// A, après Mana imposé rouge, attaque B, qui se défend complètement ou non.
fn duel(full: bool) -> GameState {
    let plain = Hex::new(1, 0);
    let state = placed(&exploiting(&day(2), RED), B, plain);
    let state = placed(&state, A, plain);
    let state = act(&state, Action::AttackPlayer { defender: B });
    act(&state, Action::AttendDuel { full })
}

// C46 — Compendium, *Skill Tokens* S6 ; MKUE p. 12, 3.
#[test]
fn partial_defense_escapes_turn_effects() {
    let determination = basic(BasicAction::Determination, 1);
    let rage = basic(BasicAction::Rage, 1);
    let blocking = |full: bool| {
        let mut state = with_hand(&duel(full), B, &[determination, stamina()]);
        state = with_hand(&state, A, &[rage]);
        // Jusqu'à l'attaque de A en mêlée, que B peut parer.
        loop {
            if picker(&state) == A && !plays(&state, rage, false).is_empty() {
                state = act(&state, plays(&state, rage, false).remove(0));
                state = act(&state, Action::DeclareDuelAttack);
                assert_eq!(picker(&state), B);
                return strong_with(&state, determination, BLUE);
            }
            state = act(&state, Action::PassDuelAttack);
        }
    };
    assert_eq!(
        duel(false).duel().expect("duel").attendance,
        Some(Attendance::Partial)
    );
    let (events, partial) = blocking(false);
    assert!(given_wounds(&events).is_empty());
    assert_eq!(wounds(&partial, B), 0);
    let (events, full) = blocking(true);
    assert_eq!(given_wounds(&events), [exploit_wound(B, BLUE)]);
    assert_eq!(full.combat(B).expect("combat").wounds_to_hand, 1);
}

// C48 — spec #206, « Effets subis ».
#[test]
fn suffered_effects_list_until_end_of_turn() {
    let herbalists = unit(Unit::Herbalists, 1);
    let flow = spell(Spell::EnergyFlow);
    let state = pass(&pass(&recruited(&day(3), B, herbalists)));
    assert_eq!(picker(&state), C);
    let state = apply(
        state,
        &Event::UnitSpentByOther {
            by: C,
            spell: flow,
            owner: B,
            unit: herbalists,
        },
    );
    let state = owning(&pass(&state), A, Skill::HealingRitual);
    let state = placed(&placed(&state, B, Hex::new(1, 0)), C, Hex::new(5, 0));
    let state = act(&with_wounds(&state, A, 1), ritual(GIVE, Some(B)));
    let state = pass(&state);
    assert_eq!(picker(&state), B);
    let expected = [
        Suffered {
            by: C,
            source: RivalSource::Card(flow),
            kind: SufferedKind::UnitSpent(herbalists),
        },
        Suffered {
            by: A,
            source: RivalSource::Skill(Skill::HealingRitual),
            kind: SufferedKind::Wound,
        },
    ];
    assert_eq!(view(&state, B).suffered, expected);
    assert!(is_spent(&state, B, herbalists));
    let state = pass(&state);
    assert!(state.suffered(B).is_empty());
}

// --- Après l'annonce de la fin de la manche ---

// L4 — Compendium, *Healing Ritual* O5.
#[test]
fn healing_ritual_only_throws_after_the_announcement() {
    let state = announced(&ritual_state(2, 1, 4), B);
    assert_eq!(
        skill_uses(&state, Skill::HealingRitual),
        [ritual(THROW_ONE, None), ritual(THROW_TWO, None)]
    );
    // Avant l'annonce, les deux Blessures ne vont pas à la pile : une à chacun.
    assert!(!legal(&ritual_state(2, 1, 4)).contains(&ritual(THROW_TWO, None)));
}

// L5 — Compendium, *Skill Tokens* S5.
#[test]
fn source_freeze_unavailable_after_the_announcement() {
    let state = owning(&day(2), A, Skill::SourceFreeze);
    assert_eq!(skill_uses(&state, Skill::SourceFreeze).len(), 1);
    assert!(skill_uses(&announced(&state, B), Skill::SourceFreeze).is_empty());
}

// L6 — Compendium, *Skill Tokens* S5.
#[test]
fn prayer_of_weather_only_helps_its_owner_after_the_announcement() {
    let state = dancing(&announced(&day(3), B));
    assert_eq!(cost(&state, A, Terrain::Swamp), Some(3));
    assert_eq!(cost(&state, C, Terrain::Plains), Some(2));
    assert_eq!(
        skill_state(&state, A, Skill::PrayerOfWeather),
        Some(SkillState::Flipped)
    );
}

// L7 — Compendium, *Skill Tokens* S5.
#[test]
fn mana_exploit_only_gives_its_token_after_the_announcement() {
    let state = exploiting(&announced(&day(3), B), RED);
    assert_eq!(state.mana_tokens(A), [RED]);
    assert_eq!(
        skill_state(&state, A, Skill::ManaExploit),
        Some(SkillState::Flipped)
    );
    assert_eq!(state.payment_wounds(C, BLUE), 0);
}

// L8 — Compendium, *End of Round* S2.
#[test]
fn effects_in_place_survive_the_announcement() {
    let state = announced(&pass(&exploiting(&day(3), RED)), A);
    assert_eq!(picker(&state), B);
    let state = with_hand(&state, B, &[stamina()]);
    let (events, _) = strong_with(&state, stamina(), BLUE);
    assert_eq!(given_wounds(&events), [exploit_wound(B, BLUE)]);
}

// L11 — Compendium, *Skill Tokens* S4.
#[test]
fn center_skill_of_a_last_turn_returns_with_the_round() {
    // La manche finit sans autre tour de A.
    let state = after(
        &pass(&exploiting(&day(2), RED)),
        &[
            Event::RoundEnded { round: 1 },
            Event::RoundStarted {
                round: 2,
                time_of_day: arcanum_core::TimeOfDay::Night,
            },
        ],
    );
    assert!(state.center_advantages(A).is_empty());
    assert_eq!(
        skill_state(&state, A, Skill::ManaExploit),
        Some(SkillState::Ready)
    );
}

// Le héros du propriétaire ne compte pas : une compétence de l'offre commune vaut pour qui la possède.
#[test]
fn competitive_skill_belongs_to_whoever_owns_it() {
    let config = GameConfig {
        heroes: vec![Hero::Tovak, Hero::Goldyx],
        ..config(blitz(), 2)
    };
    let state = arcanum_core::new_game(&config, &mut config.rngs())
        .iter()
        .fold(GameState::default(), apply);
    let state = placed(&with_tactics(state), B, Hex::new(2, 0));
    let state = with_wounds(&owning(&state, A, Skill::HealingRitual), A, 1);
    assert!(legal(&state).contains(&ritual(GIVE, Some(B))));
}
