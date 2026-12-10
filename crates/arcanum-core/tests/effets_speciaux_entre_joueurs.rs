//! Scénarios de la spec #228 : les effets qui visent un ennemi, joués contre les unités de l'autre
//! joueur dans un combat entre joueurs. État posé comme la spec #194 (`duel/mod.rs`) : Conquête
//! éclair à 2, Arythea (A) puis Norowas (B) ; cartes, unités et mana donnés par des événements.

mod duel;

use arcanum_core::{
    Action, Artifact, BasicColor, CardId, CardPlay, DeedCard, DuelTarget, DuelUnitChange, Event,
    GameConfig, GameState, Hero, ManaColor, PlayerId, Scenario, SidewaysEffect, Skill, Spell,
    TimeOfDay, Unit, UnitCard, apply, new_game, view,
};
use duel::*;

// --- Aides ---

fn unit(unit: Unit) -> UnitCard {
    UnitCard::new(unit, 1)
}

fn spell(spell: Spell) -> CardId {
    CardId::new(DeedCard::Spell(spell), 1)
}

fn artifact(artifact: Artifact) -> CardId {
    CardId::new(DeedCard::Artifact(artifact), 1)
}

/// État posé : `card` dans la main de `player`.
fn drawn(state: &GameState, player: PlayerId, card: CardId) -> GameState {
    apply(state.clone(), &Event::CardDrawn { player, card })
}

fn black(state: &GameState, player: PlayerId) -> GameState {
    apply(
        state.clone(),
        &Event::ManaTokenGained {
            player,
            color: ManaColor::Black,
        },
    )
}

/// État posé : `count` unités de `player`, recrutées.
fn with_units(state: &GameState, player: PlayerId, units: &[UnitCard]) -> GameState {
    units.iter().fold(state.clone(), |state, &card| {
        recruited(&state, player, card)
    })
}

/// La carte et sa façon d'être jouée, pour une action de la main : (carte, renforcée, option).
fn card_play(action: &Action) -> Option<(CardId, bool, u8)> {
    match action {
        Action::PlayCard { card, play } => Some(match *play {
            CardPlay::Basic { option, .. } | CardPlay::Artifact { option, .. } => {
                (*card, false, option)
            }
            CardPlay::Strong { option, .. }
            | CardPlay::Boosted { option, .. }
            | CardPlay::ThrowAway { option, .. } => (*card, true, option),
            CardPlay::Cast { option, black, .. } => (*card, black.is_some(), option),
            CardPlay::Sideways(_) | CardPlay::SidewaysSkill { .. } => return None,
        }),
        _ => None,
    }
}

/// L'action légale qui joue `card` (renforcée ou non, option `option`) contre ces unités.
fn against(
    state: &GameState,
    card: CardId,
    strong: bool,
    option: u8,
    targets: &[UnitCard],
) -> Option<Action> {
    legal(state).into_iter().find(|candidate| match candidate {
        Action::OnDuelUnits { action, units } => {
            card_play(action) == Some((card, strong, option)) && units == targets
        }
        _ => false,
    })
}

/// L'action légale qui joue `card` sans unité visée.
fn plain(state: &GameState, card: CardId, strong: bool, option: u8) -> Option<Action> {
    legal(state)
        .into_iter()
        .find(|candidate| card_play(candidate) == Some((card, strong, option)))
}

/// Les unités visées par les actions légales `OnDuelUnits`.
fn targeted_units(state: &GameState) -> Vec<UnitCard> {
    legal(state)
        .into_iter()
        .filter_map(|candidate| match candidate {
            Action::OnDuelUnits { units, .. } => Some(units),
            _ => None,
        })
        .flatten()
        .collect()
}

/// En mêlée, l'attaquant joue une carte de côté (Attaque 1) et valide ; l'autre pare de 0 : les
/// cibles des dégâts et leur coût.
fn melee_costs(state: &GameState) -> Vec<(DuelTarget, u32)> {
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
    let state = act(state, sideways);
    costs_after_declare(&state)
}

/// L'attaquant valide l'attaque en cours, l'autre pare de 0 : les cibles et leur coût.
fn costs_after_declare(state: &GameState) -> Vec<(DuelTarget, u32)> {
    let state = act(state, Action::DeclareDuelAttack);
    let state = act(&state, Action::DeclareDuelBlock);
    view(&state, picker(&state))
        .duel
        .expect("un combat entre joueurs")
        .targets
        .into_iter()
        .map(|target| (target.target, target.cost))
        .collect()
}

fn cost(costs: &[(DuelTarget, u32)], unit: UnitCard) -> Option<u32> {
    costs
        .iter()
        .find_map(|&(target, cost)| (target == DuelTarget::Unit(unit)).then_some(cost))
}

fn affected(events: &[Event], unit: UnitCard) -> Vec<DuelUnitChange> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::DuelUnitAffected {
                unit: affected,
                change,
                ..
            } if *affected == unit => Some(*change),
            _ => None,
        })
        .collect()
}

/// Une partie de nuit, A avant B (le mana noir sert de nuit, MKUE p. 4, 3.b).
fn night_start() -> GameState {
    let config = config(Scenario::blitz_conquest());
    let events = new_game(&config, &mut config.rngs());
    let new = events.iter().fold(GameState::default(), apply);
    let mut started = apply(
        new,
        &Event::RoundStarted {
            round: 2,
            time_of_day: TimeOfDay::Night,
        },
    );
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
    started
}

/// De nuit, A attaque B sur `hex` ; B choisit la défense complète.
fn night_duel_on(hex: arcanum_core::Hex) -> GameState {
    act(
        &attacked_on_from(keep_of_b_from(night_start()), hex),
        attend(true),
    )
}

// --- Viser une unité (MKUE p. 13, *Special Combat Effects* 2) ---

// C1, L1 — MKUE p. 13, 2 et 2.d : Secousse sur une unité de l'autre ; ni le héros, ni ses unités.
#[test]
fn tremor_lowers_unit_cost() {
    let crossbowmen = unit(Unit::UtemCrossbowmen);
    let peasants = unit(Unit::Peasants);
    let state = with_units(&duel_on(PLAIN, true), B, &[crossbowmen]);
    let state = with_units(&state, A, &[peasants]);
    let state = token(
        &drawn(&melee(state), A, spell(Spell::Tremor)),
        A,
        BasicColor::Green,
    );
    assert_eq!(picker(&state), A);
    assert!(!targeted_units(&state).contains(&peasants));
    let tremor = against(&state, spell(Spell::Tremor), false, 0, &[crossbowmen])
        .expect("Secousse sur les Arbalétriers");
    assert_eq!(plain(&state, spell(Spell::Tremor), false, 0), None);
    let events = events_of(&state, &tremor);
    assert_eq!(
        affected(&events, crossbowmen),
        vec![DuelUnitChange::ArmorReduced(3)]
    );
    let state = events.iter().fold(state, apply);
    assert_eq!(cost(&melee_costs(&state), crossbowmen), Some(1));
}

// C2, L1 — MKUE p. 13, 2 : Secousse, option « tous » ; une unité blessée n'est pas touchée.
#[test]
fn tremor_all_units() {
    let crossbowmen = unit(Unit::UtemCrossbowmen);
    let peasants = unit(Unit::Peasants);
    let golems = unit(Unit::GuardianGolems);
    let alone = token(
        &drawn(&melee(duel_on(PLAIN, true)), A, spell(Spell::Tremor)),
        A,
        BasicColor::Green,
    );
    // Sans unité, « tous » n'apporte rien.
    assert_eq!(plain(&alone, spell(Spell::Tremor), false, 1), None);
    let state = with_units(&alone, B, &[peasants, crossbowmen, golems]);
    let state = apply(
        state,
        &Event::UnitWounded {
            player: B,
            unit: golems,
            wounds: 1,
        },
    );
    let all = plain(&state, spell(Spell::Tremor), false, 1).expect("Secousse, tous");
    let events = events_of(&state, &all);
    assert!(affected(&events, golems).is_empty());
    let state = events.iter().fold(state, apply);
    let costs = melee_costs(&state);
    assert_eq!(cost(&costs, peasants), Some(1));
    assert_eq!(cost(&costs, crossbowmen), Some(2));
}

// C3, L2 — MKUE p. 13, 2.a : un effet rouge ne touche pas une unité résistante au Feu.
#[test]
fn red_effect_spares_fire_resistant_unit() {
    let peasants = unit(Unit::Peasants);
    let fire_golems = unit(Unit::FireGolems);
    let state = with_units(&duel_on(PLAIN, true), B, &[peasants, fire_golems]);
    let state = token(
        &drawn(&melee(state), A, spell(Spell::Demolish)),
        A,
        BasicColor::Red,
    );
    let demolish = plain(&state, spell(Spell::Demolish), false, 0).expect("Démolition");
    let events = events_of(&state, &demolish);
    assert_eq!(
        affected(&events, peasants),
        vec![DuelUnitChange::ArmorReduced(1)]
    );
    assert!(affected(&events, fire_golems).is_empty());
    let costs = melee_costs(&events.iter().fold(state, apply));
    assert_eq!(cost(&costs, peasants), Some(2));
    assert_eq!(cost(&costs, fire_golems), Some(8));
}

// C5 — MKUE p. 13, 2 : Exposition, l'unité perd ses résistances ; l'Attaque à distance compte.
#[test]
fn expose_removes_unit_resistances() {
    let golems = unit(Unit::GuardianGolems);
    let state = with_units(&duel_on(PLAIN, true), B, &[golems]);
    // B passe : A attaque à distance.
    let state = act(&state, Action::PassDuelAttack);
    assert_eq!(picker(&state), A);
    let state = token(
        &drawn(&state, A, spell(Spell::Expose)),
        A,
        BasicColor::White,
    );
    let expose = against(&state, spell(Spell::Expose), false, 0, &[golems]).expect("Exposition");
    let events = events_of(&state, &expose);
    assert!(affected(&events, golems).contains(&DuelUnitChange::ResistancesLost));
    let state = events.iter().fold(state, apply);
    assert_eq!(
        view(&state, A)
            .duel
            .and_then(|duel| duel.attack_in_progress),
        Some(physical(2))
    );
    assert_eq!(cost(&costs_after_declare(&state), golems), Some(3));
}

// C6 — MKUE p. 13, 2 et 3 ; D3 : Exposition de masse, sur toutes les unités ; l'option
// fortifications lève le siège seul.
#[test]
fn mass_expose_on_all_units() {
    let golems = unit(Unit::GuardianGolems);
    let fire_golems = unit(Unit::FireGolems);
    let mass = |state: &GameState| {
        let state = act(state, Action::PassDuelAttack);
        assert_eq!(picker(&state), A);
        let state = token(
            &drawn(&state, A, spell(Spell::Expose)),
            A,
            BasicColor::White,
        );
        black(&state, A)
    };
    let state = mass(&with_units(
        &night_duel_on(PLAIN),
        B,
        &[golems, fire_golems],
    ));
    let resistances =
        plain(&state, spell(Spell::Expose), true, 1).expect("Exposition de masse, résistances");
    let state = act(&state, resistances);
    let costs = costs_after_declare(&state);
    assert_eq!(cost(&costs, golems), Some(3));
    assert_eq!(cost(&costs, fire_golems), Some(4));
    let state = mass(&night_duel_on(KEEP));
    assert!(view(&state, A).duel.is_some_and(|duel| duel.siege_only));
    let fortifications =
        plain(&state, spell(Spell::Expose), true, 0).expect("Exposition de masse, fortifications");
    let state = act(&state, fortifications);
    assert!(view(&state, A).duel.is_some_and(|duel| !duel.siege_only));
}

// C7, L6 — MKUE p. 13, 2.c ; Compendium, *PvP* S9 : Tornade, en mêlée seulement, une Blessure.
#[test]
fn tornado_wounds_unit() {
    let crossbowmen = unit(Unit::UtemCrossbowmen);
    let state = with_units(&night_duel_on(PLAIN), B, &[crossbowmen]);
    let state = act(&state, Action::PassDuelAttack);
    let state = black(
        &token(
            &drawn(&state, A, spell(Spell::Whirlwind)),
            A,
            BasicColor::White,
        ),
        A,
    );
    assert_eq!(picker(&state), A);
    assert_eq!(
        against(&state, spell(Spell::Whirlwind), true, 0, &[crossbowmen]),
        None
    );
    let state = act(&state, Action::PassDuelAttack);
    assert_eq!(picker(&state), A);
    let tornado = against(&state, spell(Spell::Whirlwind), true, 0, &[crossbowmen])
        .expect("Tornade en mêlée");
    let events = events_of(&state, &tornado);
    assert!(events.contains(&Event::UnitWounded {
        player: B,
        unit: crossbowmen,
        wounds: 1,
    }));
    let state = events.iter().fold(state, apply);
    assert_eq!(cost(&melee_costs(&state), crossbowmen), None);
}

// C8, L2 — MKUE p. 13, 2.a et 2.c : Désintégration, une Blessure, les autres −1, sauf résistant
// au Feu.
#[test]
fn disintegrate_wounds_one_lowers_others() {
    let peasants = unit(Unit::Peasants);
    let crossbowmen = unit(Unit::UtemCrossbowmen);
    let fire_golems = unit(Unit::FireGolems);
    let state = with_units(
        &night_duel_on(PLAIN),
        B,
        &[peasants, crossbowmen, fire_golems],
    );
    let state = melee(state);
    let state = black(
        &token(
            &drawn(&state, A, spell(Spell::Demolish)),
            A,
            BasicColor::Red,
        ),
        A,
    );
    assert_eq!(
        against(&state, spell(Spell::Demolish), true, 0, &[fire_golems]),
        None
    );
    let disintegrate = against(&state, spell(Spell::Demolish), true, 0, &[peasants])
        .expect("Désintégration sur les Paysans");
    let events = events_of(&state, &disintegrate);
    assert!(events.contains(&Event::UnitWounded {
        player: B,
        unit: peasants,
        wounds: 1,
    }));
    assert!(affected(&events, fire_golems).is_empty());
    let costs = melee_costs(&events.iter().fold(state, apply));
    assert_eq!(cost(&costs, peasants), None);
    assert_eq!(cost(&costs, crossbowmen), Some(3));
    assert_eq!(cost(&costs, fire_golems), Some(8));
}

// C9 — MKUE p. 13, 2 : Épée de justice renforcée, plus de résistance physique ; pas de Gloire.
#[test]
fn sword_of_justice_removes_physical_resistance() {
    let golems = unit(Unit::GuardianGolems);
    let state = with_units(&duel_on(PLAIN, true), B, &[golems]);
    let state = drawn(&melee(state), A, artifact(Artifact::SwordOfJustice));
    let sword = plain(&state, artifact(Artifact::SwordOfJustice), true, 0).expect("Épée renforcée");
    let events = events_of(&state, &sword);
    assert_eq!(
        affected(&events, golems),
        vec![DuelUnitChange::ResistanceLost(
            arcanum_core::Resistance::Physical
        )]
    );
    let state = events.iter().fold(state, apply);
    let costs = melee_costs(&state);
    // L'Attaque physique 1 de côté compte double : 2 dégâts.
    assert_eq!(cost(&costs, golems), Some(3));
}

// C10 — MKUE p. 13, 2 et 2.d : Botte secrète sur une unité, −1 par résistance.
#[test]
fn resistance_break_on_unit() {
    let fire_golems = unit(Unit::FireGolems);
    let config = GameConfig {
        heroes: vec![Hero::Tovak, Hero::Norowas],
        ..config(Scenario::blitz_conquest())
    };
    let events = new_game(&config, &mut config.rngs());
    let started = choose_tactics(&events.iter().fold(GameState::default(), apply));
    let state = act(
        &attacked_on_from(keep_of_b_from(started), PLAIN),
        attend(true),
    );
    let state = with_units(&state, B, &[fire_golems]);
    let state = apply(
        melee(state),
        &Event::SkillGained {
            player: A,
            skill: Skill::ResistanceBreak,
        },
    );
    let skill = legal(&state)
        .into_iter()
        .find(|candidate| match candidate {
            Action::OnDuelUnits { action, units } => {
                matches!(
                    **action,
                    Action::UseSkill {
                        skill: Skill::ResistanceBreak,
                        ..
                    }
                ) && units == &[fire_golems]
            }
            _ => false,
        })
        .expect("Botte secrète sur le Golem de feu");
    let events = events_of(&state, &skill);
    assert_eq!(
        affected(&events, fire_golems),
        vec![DuelUnitChange::ArmorReduced(2)]
    );
    // Armure 2, doublée contre l'attaque physique.
    let costs = melee_costs(&events.iter().fold(state, apply));
    assert_eq!(cost(&costs, fire_golems), Some(4));
}

// C11 — MKUE p. 13, 3 : jusqu'à la fin du combat, puis effacé.
#[test]
fn unit_changes_last_the_duel() {
    let crossbowmen = unit(Unit::UtemCrossbowmen);
    let state = with_units(&duel_on(PLAIN, true), B, &[crossbowmen]);
    let state = act(&state, Action::PassDuelAttack);
    let state = token(
        &drawn(&state, A, spell(Spell::Tremor)),
        A,
        BasicColor::Green,
    );
    let tremor = against(&state, spell(Spell::Tremor), false, 0, &[crossbowmen])
        .expect("Secousse à distance");
    let state = act(&state, tremor);
    // A passe : la mêlée, A attaque.
    let state = act(&state, Action::PassDuelAttack);
    assert_eq!(picker(&state), A);
    assert_eq!(cost(&melee_costs(&state), crossbowmen), Some(1));
    // Deux passes en mêlée : nul, le combat finit.
    let state = act(&state, Action::PassDuelAttack);
    let state = act(&state, Action::PassDuelAttack);
    let duel = state.duel().expect("le combat du tour");
    assert!(duel.outcome.is_some());
    assert!(duel.unit_changes.is_empty());
}

// --- Empêcher d'attaquer (MKUE p. 13, 4) ---

/// Le joueur qui doit choisir active la capacité `ability` de son unité `unit`.
fn activate(state: &GameState, unit: UnitCard, ability: u8) -> GameState {
    let action = legal(state)
        .into_iter()
        .find(|action| {
            matches!(action, Action::ActivateUnit { unit: activated, ability: a, .. }
                if *activated == unit && *a == ability)
        })
        .unwrap_or_else(|| panic!("{unit:?}, capacité {ability}"));
    act(state, action)
}

/// B, défenseur complet, attaque le premier à distance avec Célérité renforcée (Attaque à distance
/// 3) et ces unités (capacité, mana rouge donné), puis valide ; A pare.
fn b_ranged_with(state: GameState, units: &[(UnitCard, u8)]) -> GameState {
    let state = token(&state, B, BasicColor::White);
    let (state, swiftness) = given(&state, B, arcanum_core::BasicAction::Swiftness);
    let mut state = played(&state, swiftness, true, 0);
    for &(unit, ability) in units {
        state = activate(&token(&state, B, BasicColor::Red), unit, ability);
    }
    let state = act(&state, Action::DeclareDuelAttack);
    assert_eq!(picker(&state), A);
    state
}

fn attack_total(state: &GameState) -> Option<u32> {
    state
        .duel()
        .and_then(|duel| duel.attack)
        .map(|points| points.physical + points.fire + points.ice + points.cold_fire)
}

fn cancelled(events: &[Event], unit: UnitCard) -> Option<arcanum_core::ElementPoints> {
    events.iter().find_map(|event| match event {
        Event::DuelContributionCancelled {
            unit: cancelled,
            points,
            ..
        } if *cancelled == unit => Some(*points),
        _ => None,
    })
}

// C21 — MKUE p. 13, 4 : Tourbillon retire la part des Arbalétriers ; ils restent épuisés.
#[test]
fn whirlwind_cancels_unit_contribution() {
    let crossbowmen = unit(Unit::UtemCrossbowmen);
    let state = with_units(&duel_on(PLAIN, true), B, &[crossbowmen]);
    let state = b_ranged_with(state, &[(crossbowmen, 1)]);
    assert_eq!(attack_total(&state), Some(5));
    let state = token(
        &drawn(&state, A, spell(Spell::Whirlwind)),
        A,
        BasicColor::White,
    );
    let whirlwind = against(&state, spell(Spell::Whirlwind), false, 0, &[crossbowmen])
        .expect("Tourbillon sur les Arbalétriers");
    let events = events_of(&state, &whirlwind);
    assert_eq!(cancelled(&events, crossbowmen), Some(physical(2)));
    let state = events.iter().fold(state, apply);
    assert_eq!(attack_total(&state), Some(3));
    assert!(
        state
            .units(B)
            .iter()
            .any(|owned| owned.card == crossbowmen && !owned.ready)
    );
    let events = events_of(&state, &Action::DeclareDuelBlock);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::DuelBlockDeclared { damage: 3, .. }))
    );
}

// C22, L4, L5 — MKUE p. 13, 4 ; D2 : seulement en parant, contre une unité qui a contribué, une
// fois.
#[test]
fn prevent_attack_only_while_blocking_a_unit() {
    let crossbowmen = unit(Unit::UtemCrossbowmen);
    let whirlwind = spell(Spell::Whirlwind);
    // Dans l'étape d'attaque de A.
    let state = with_units(&duel_on(PLAIN, true), B, &[crossbowmen]);
    let attacking = token(
        &drawn(&act(&state, Action::PassDuelAttack), A, whirlwind),
        A,
        BasicColor::White,
    );
    assert_eq!(picker(&attacking), A);
    assert_eq!(
        against(&attacking, whirlwind, false, 0, &[crossbowmen]),
        None
    );
    assert_eq!(plain(&attacking, whirlwind, false, 0), None);
    // Contre une attaque de cartes seules.
    let cards_only = token(
        &drawn(&b_ranged_with(state.clone(), &[]), A, whirlwind),
        A,
        BasicColor::White,
    );
    assert_eq!(
        against(&cards_only, whirlwind, false, 0, &[crossbowmen]),
        None
    );
    assert_eq!(plain(&cards_only, whirlwind, false, 0), None);
    // Une unité déjà annulée.
    let state = b_ranged_with(state, &[(crossbowmen, 1)]);
    let state = token(
        &token(&drawn(&state, A, whirlwind), A, BasicColor::White),
        A,
        BasicColor::White,
    );
    let state = drawn(&state, A, CardId::new(DeedCard::Spell(Spell::Whirlwind), 2));
    let first = against(&state, whirlwind, false, 0, &[crossbowmen]).expect("Tourbillon");
    let state = act(&state, first);
    assert!(!targeted_units(&state).contains(&crossbowmen));
}

// C23 — MKUE p. 13, 4 et 2 : Frisson annule et ôte la résistance au Feu ; Frisson fatal, −4.
#[test]
fn chill_cancels_and_changes_unit() {
    let fire_golems = unit(Unit::FireGolems);
    let state = with_units(&duel_on(PLAIN, true), B, &[fire_golems]);
    let state = b_ranged_with(state, &[(fire_golems, 1)]);
    let state = token(&drawn(&state, A, spell(Spell::Chill)), A, BasicColor::Blue);
    let chill = against(&state, spell(Spell::Chill), false, 0, &[fire_golems]).expect("Frisson");
    let events = events_of(&state, &chill);
    assert_eq!(
        cancelled(&events, fire_golems),
        Some(arcanum_core::ElementPoints {
            fire: 4,
            ..Default::default()
        })
    );
    assert_eq!(
        affected(&events, fire_golems),
        vec![DuelUnitChange::ResistanceLost(
            arcanum_core::Resistance::Fire
        )]
    );
    // La parade (0) contre Célérité, puis la mêlée : A attaque de Feu, le Golem coûte 4.
    let state = act(&events.iter().fold(state, apply), Action::DeclareDuelBlock);
    let state = act(
        &act(&state, assign(DuelTarget::Hero)),
        Action::EndDuelDamage,
    );
    let state = melee(state);
    let state = token(&state, A, BasicColor::Red);
    let (state, versatility) = given(&state, A, arcanum_core::BasicAction::BattleVersatility);
    let state = played(&state, versatility, true, 2);
    assert_eq!(cost(&costs_after_declare(&state), fire_golems), Some(4));
    // Frisson fatal : annulé, armure −4.
    let state = with_units(&night_duel_on(PLAIN), B, &[fire_golems]);
    let state = b_ranged_with(state, &[(fire_golems, 1)]);
    let state = black(
        &token(&drawn(&state, A, spell(Spell::Chill)), A, BasicColor::Blue),
        A,
    );
    let lethal =
        against(&state, spell(Spell::Chill), true, 0, &[fire_golems]).expect("Frisson fatal");
    let events = events_of(&state, &lethal);
    assert!(cancelled(&events, fire_golems).is_some());
    assert_eq!(
        affected(&events, fire_golems),
        vec![DuelUnitChange::ArmorReduced(4)]
    );
}

/// En mêlée, A passe ; B attaque avec ces unités (capacité, mana bleu donné), puis valide.
fn b_melee_with(state: GameState, units: &[(UnitCard, u8)]) -> GameState {
    let state = act(&melee(state), Action::PassDuelAttack);
    assert_eq!(picker(&state), B);
    let mut state = state;
    for &(unit, ability) in units {
        state = activate(&token(&state, B, BasicColor::Blue), unit, ability);
    }
    let state = act(&state, Action::DeclareDuelAttack);
    assert_eq!(picker(&state), A);
    state
}

// C4, L2 — MKUE p. 13, 2.b : un effet bleu ne touche pas une unité résistante à la Glace, ni
// celle qui porte la Bannière de protection.
#[test]
fn blue_effect_spares_ice_resistant_unit() {
    let ice_golems = unit(Unit::IceGolems);
    let peasants = unit(Unit::Peasants);
    let crossbowmen = unit(Unit::UtemCrossbowmen);
    let state = with_units(
        &duel_on(PLAIN, true),
        B,
        &[ice_golems, peasants, crossbowmen],
    );
    let state = [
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
    let state = b_melee_with(state, &[(ice_golems, 1), (peasants, 0), (crossbowmen, 0)]);
    let state = token(&drawn(&state, A, spell(Spell::Chill)), A, BasicColor::Blue);
    assert!(against(&state, spell(Spell::Chill), false, 0, &[crossbowmen]).is_some());
    assert!(!targeted_units(&state).contains(&ice_golems));
    assert!(!targeted_units(&state).contains(&peasants));
}

// C24 — MKUE p. 13, 4 et 2.b : les Glaceurs d'Amotep annulent et baissent l'armure, pas sur un
// Golem de glace.
#[test]
fn amotep_freezers_cancel_and_lower() {
    let freezers = unit(Unit::AmotepFreezers);
    let ice_golems = unit(Unit::IceGolems);
    let crossbowmen = unit(Unit::UtemCrossbowmen);
    let state = with_units(&duel_on(PLAIN, true), A, &[freezers]);
    let state = with_units(&state, B, &[ice_golems, crossbowmen]);
    let state = b_melee_with(state, &[(ice_golems, 1), (crossbowmen, 0)]);
    let state = token(&state, A, BasicColor::Blue);
    let targets: Vec<Vec<UnitCard>> = legal(&state)
        .into_iter()
        .filter_map(|action| match action {
            Action::OnDuelUnits { action, units }
                if matches!(*action, Action::ActivateUnit { unit, .. } if unit == freezers) =>
            {
                Some(units)
            }
            _ => None,
        })
        .collect();
    assert!(!targets.is_empty());
    assert!(targets.iter().all(|units| units == &[crossbowmen]));
    let freeze = legal(&state)
        .into_iter()
        .find(
            |action| matches!(action, Action::OnDuelUnits { units, .. } if units == &[crossbowmen]),
        )
        .expect("Glaceurs sur les Arbalétriers");
    let events = events_of(&state, &freeze);
    assert_eq!(cancelled(&events, crossbowmen), Some(physical(3)));
    assert_eq!(
        affected(&events, crossbowmen),
        vec![DuelUnitChange::ArmorReduced(3)]
    );
}

// C25 — MKUE p. 13, 4 : la Bannière de peur annule une unité, Gloire +1 ; renforcée, jusqu'à 3.
#[test]
fn banner_of_fear_cancels_units() {
    let peasants = unit(Unit::Peasants);
    let crossbowmen = unit(Unit::UtemCrossbowmen);
    let fire_golems = unit(Unit::FireGolems);
    let fear = artifact(Artifact::BannerOfFear);
    let state = with_units(&duel_on(PLAIN, true), A, &[peasants]);
    let state = with_units(&state, B, &[crossbowmen, fire_golems]);
    let state = [
        Event::CardDrawn {
            player: A,
            card: fear,
        },
        Event::BannerAssigned {
            player: A,
            card: fear,
            unit: peasants,
        },
    ]
    .iter()
    .fold(state, apply);
    let state = b_ranged_with(state, &[(crossbowmen, 1), (fire_golems, 1)]);
    let banner = legal(&state)
        .into_iter()
        .find(|action| match action {
            Action::OnDuelUnits { action, units } => {
                matches!(**action, Action::UseBanner { unit, .. } if unit == peasants)
                    && units == &[crossbowmen]
            }
            _ => false,
        })
        .expect("Bannière de peur sur les Arbalétriers");
    let events = events_of(&state, &banner);
    assert_eq!(cancelled(&events, crossbowmen), Some(physical(2)));
    assert!(events.contains(&Event::FameGained { player: A, fame: 1 }));
    let after = events.iter().fold(state.clone(), apply);
    assert!(
        after
            .units(A)
            .iter()
            .any(|owned| owned.card == peasants && !owned.ready)
    );
    assert_eq!(attack_total(&after), Some(7));
    // Renforcée, de la main : les deux unités.
    let other = CardId::new(DeedCard::Artifact(Artifact::BannerOfFear), 2);
    let state = drawn(&state, A, other);
    let strong = against(&state, other, true, 0, &[crossbowmen, fire_golems])
        .expect("Bannière de peur renforcée");
    let state = act(&state, strong);
    assert_eq!(attack_total(&state), Some(3));
}

// C26 — MKUE p. 13, 4 ; spec 057 : Ailes de la nuit, une unité gratuite, la deuxième pour 1
// Mouvement.
#[test]
fn wings_of_night_cancel_units_for_move() {
    let crossbowmen = unit(Unit::UtemCrossbowmen);
    let fire_golems = unit(Unit::FireGolems);
    let wings = spell(Spell::WingsOfWind);
    let state = with_units(&night_duel_on(PLAIN), B, &[crossbowmen, fire_golems]);
    let state = b_ranged_with(state, &[(crossbowmen, 1), (fire_golems, 1)]);
    let state = black(&token(&drawn(&state, A, wings), A, BasicColor::White), A);
    assert!(against(&state, wings, true, 0, &[crossbowmen]).is_some());
    assert_eq!(
        against(&state, wings, true, 0, &[crossbowmen, fire_golems]),
        None
    );
    // État posé : 1 point de Mouvement.
    let card = state.hand(A)[0];
    let state = apply(
        state,
        &Event::CardPlayed {
            player: A,
            card,
            play: CardPlay::Sideways(SidewaysEffect::Move),
            effect: arcanum_core::Effect::Move(1),
        },
    );
    let both = against(&state, wings, true, 0, &[crossbowmen, fire_golems]).expect("les deux");
    let state = act(&state, both);
    assert_eq!(attack_total(&state), Some(3));
    assert_eq!(state.move_points(A), 0);
}

// --- Unité fortifiée (D1) ---

// C12 — Compendium, *Combat* S10 ; D1 : Tremblement de terre, −6 sur une unité du défenseur
// dans sa forteresse, −3 sur une plaine ; une unité de l'agresseur n'est jamais fortifiée.
#[test]
fn earthquake_double_on_fortified_unit() {
    let freezers = unit(Unit::AmotepFreezers);
    let earthquake = |state: GameState, caster: PlayerId, target: UnitCard| {
        let state = black(
            &token(
                &drawn(&state, caster, spell(Spell::Tremor)),
                caster,
                BasicColor::Green,
            ),
            caster,
        );
        let action = against(&state, spell(Spell::Tremor), true, 0, &[target])
            .expect("Tremblement de terre");
        affected(&events_of(&state, &action), target)
    };
    for (hex, by) in [(KEEP, 6), (PLAIN, 3)] {
        let state = with_units(&night_duel_on(hex), B, &[freezers]);
        let state = act(&state, Action::PassDuelAttack);
        assert_eq!(picker(&state), A);
        assert_eq!(
            earthquake(state, A, freezers),
            vec![DuelUnitChange::ArmorReduced(by)]
        );
    }
    // B, dans sa forteresse, contre les Glaceurs de A.
    let state = with_units(&night_duel_on(KEEP), A, &[freezers]);
    assert_eq!(picker(&state), B);
    assert_eq!(
        earthquake(state, B, freezers),
        vec![DuelUnitChange::ArmorReduced(3)]
    );
}

// C13, L7 — Compendium, *Combat* S10 ; D1 : les Illusionnistes ne visent pas une unité
// fortifiée ; après une Démolition, si.
#[test]
fn illusionists_spare_fortified_units() {
    let illusionists = unit(Unit::Illusionists);
    let crossbowmen = unit(Unit::UtemCrossbowmen);
    let state = with_units(&duel_on(KEEP, true), A, &[illusionists]);
    let state = with_units(&state, B, &[crossbowmen]);
    let state = b_ranged_with(state, &[(crossbowmen, 1)]);
    let state = token(&state, A, BasicColor::White);
    assert!(!targeted_units(&state).contains(&crossbowmen));
    let state = token(
        &drawn(&state, A, spell(Spell::Demolish)),
        A,
        BasicColor::Red,
    );
    let demolish = plain(&state, spell(Spell::Demolish), false, 0).expect("Démolition");
    let state = act(&state, demolish);
    assert!(legal(&state).iter().any(|action| matches!(
        action,
        Action::OnDuelUnits { action, units }
            if matches!(**action, Action::ActivateUnit { unit, .. } if unit == illusionists)
                && units == &[crossbowmen]
    )));
}

// --- Parade : l'ennemi paré (MKUE p. 13, 2.e) ---

/// B, défenseur complet, attaque le premier à distance avec ces unités seules (mana rouge
/// donné), puis valide ; A pare.
fn b_units_ranged(state: GameState, units: &[(UnitCard, u8)]) -> GameState {
    let mut state = state;
    for &(unit, ability) in units {
        state = activate(&token(&state, B, BasicColor::Red), unit, ability);
    }
    let state = act(&state, Action::DeclareDuelAttack);
    assert_eq!(picker(&state), A);
    state
}

fn ice_shield() -> CardId {
    CardId::new(
        DeedCard::Advanced(arcanum_core::AdvancedAction::IceShield),
        1,
    )
}

fn armor_reduction(state: &GameState, owner: PlayerId, unit: UnitCard) -> u8 {
    state
        .duel()
        .and_then(|duel| {
            duel.unit_changes
                .iter()
                .find(|changes| changes.owner == owner && changes.unit == unit)
                .map(|changes| changes.armor_reduction)
        })
        .unwrap_or(0)
}

// C14 — MKUE p. 13, 2.e : Bouclier de glace renforcé, −3 à une unité qui a contribué.
#[test]
fn ice_shield_lowers_contributing_unit() {
    let crossbowmen = unit(Unit::UtemCrossbowmen);
    let state = with_units(&duel_on(PLAIN, true), B, &[crossbowmen]);
    let state = b_ranged_with(state, &[(crossbowmen, 1)]);
    let state = token(&drawn(&state, A, ice_shield()), A, BasicColor::Blue);
    assert_eq!(plain(&state, ice_shield(), true, 0), None);
    let shield = against(&state, ice_shield(), true, 0, &[crossbowmen]).expect("Bouclier de glace");
    let state = act(&state, shield);
    assert_eq!(armor_reduction(&state, B, crossbowmen), 3);
    let state = act(&state, Action::DeclareDuelBlock);
    assert_eq!(armor_reduction(&state, B, crossbowmen), 3);
}

// C15 — MKUE p. 13, 2.e : sans unité dans l'attaque, la Parade de glace 3 seule.
#[test]
fn ice_shield_without_unit_only_blocks() {
    let crossbowmen = unit(Unit::UtemCrossbowmen);
    let state = with_units(&duel_on(PLAIN, true), B, &[crossbowmen]);
    let state = b_ranged_with(state, &[]);
    let state = token(&drawn(&state, A, ice_shield()), A, BasicColor::Blue);
    assert!(targeted_units(&state).is_empty());
    let shield = plain(&state, ice_shield(), true, 0).expect("Bouclier de glace, parade");
    let events = events_of(&state, &shield);
    assert!(affected(&events, crossbowmen).is_empty());
    let state = events.iter().fold(state, apply);
    let block = view(&state, A).duel.and_then(|duel| duel.block_in_progress);
    assert_eq!(block.map(|block| block.total), Some(3));
}

// C16, L9 — MKUE p. 13, 2.e : Bouclier explosif, une Blessure si la parade ramène l'attaque à 0.
#[test]
fn exploding_shield_needs_attack_to_zero() {
    let crossbowmen = unit(Unit::UtemCrossbowmen);
    let shield = spell(Spell::BurningShield);
    let block = |state: GameState| {
        let state = black(&token(&drawn(&state, A, shield), A, BasicColor::Red), A);
        let explode = against(&state, shield, true, 0, &[crossbowmen]).expect("Bouclier explosif");
        events_of(&act(&state, explode), &Action::DeclareDuelBlock)
    };
    let wounded = Event::UnitWounded {
        player: B,
        unit: crossbowmen,
        wounds: 1,
    };
    let state = with_units(&night_duel_on(PLAIN), B, &[crossbowmen]);
    let events = block(b_units_ranged(state.clone(), &[(crossbowmen, 1)]));
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::DuelBlockDeclared { damage: 0, .. }))
    );
    assert!(events.contains(&wounded));
    let events = block(b_ranged_with(state, &[(crossbowmen, 1)]));
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::DuelBlockDeclared { damage: 3, .. }))
    );
    assert!(!events.contains(&wounded));
}

// C17, L9 — MKUE p. 13, 2.e ; Compendium, *PvP* S9 : Bouclier ardent, l'Attaque de feu 4 en
// mêlée ; perdue si le combat finit avant.
#[test]
fn burning_shield_deferred_attack_in_melee() {
    let crossbowmen = unit(Unit::UtemCrossbowmen);
    let shield = spell(Spell::BurningShield);
    let state = with_units(&duel_on(PLAIN, true), B, &[crossbowmen]);
    let state = b_units_ranged(state, &[(crossbowmen, 1)]);
    let state = token(&drawn(&state, A, shield), A, BasicColor::Red);
    let burning = plain(&state, shield, false, 0).expect("Bouclier ardent");
    let state = act(&act(&state, burning), Action::DeclareDuelBlock);
    // A attaque à distance : pas encore.
    assert_eq!(picker(&state), A);
    assert!(!legal(&state).contains(&Action::UseDeferredAttack));
    let state = melee(state);
    assert_eq!(picker(&state), A);
    let used = act(&state, Action::UseDeferredAttack);
    assert_eq!(
        view(&used, A).duel.and_then(|duel| duel.attack_in_progress),
        Some(arcanum_core::ElementPoints {
            fire: 4,
            ..Default::default()
        })
    );
    // Deux passes en mêlée : le combat finit, l'attaque différée est perdue.
    let state = act(&act(&state, Action::PassDuelAttack), Action::PassDuelAttack);
    assert!(state.duel().is_some_and(|duel| duel.outcome.is_some()));
    assert!(!state.modifiers(A).iter().any(|modifier| matches!(
        modifier.kind,
        arcanum_core::ModifierKind::DeferredAttack { .. }
    )));
}

// --- Nombre d'ennemis (MKUE p. 13, 2.f) ---

// C18 — MKUE p. 13, 2.f : en attaquant, les unités disponibles de l'autre, plus son héros.
#[test]
fn flame_wave_counts_units_and_hero_when_attacking() {
    let peasants = unit(Unit::Peasants);
    let crossbowmen = unit(Unit::UtemCrossbowmen);
    let state = with_units(&night_duel_on(PLAIN), B, &[peasants, crossbowmen]);
    let state = melee(state);
    let state = black(
        &token(
            &drawn(&state, A, spell(Spell::FlameWall)),
            A,
            BasicColor::Red,
        ),
        A,
    );
    let wave = plain(&state, spell(Spell::FlameWall), true, 0).expect("Déluge de flammes");
    let state = act(&state, wave);
    assert_eq!(
        view(&state, A)
            .duel
            .and_then(|duel| duel.attack_in_progress),
        Some(arcanum_core::ElementPoints {
            fire: 11,
            ..Default::default()
        })
    );
}

// C19 — MKUE p. 13, 2.f : en parant, les unités qui contribuent comptent ; une blessée, non.
#[test]
fn flame_wave_counts_contributing_units_when_blocking() {
    let peasants = unit(Unit::Peasants);
    let crossbowmen = unit(Unit::UtemCrossbowmen);
    let golems = unit(Unit::GuardianGolems);
    let state = with_units(&night_duel_on(PLAIN), B, &[peasants, crossbowmen, golems]);
    let state = apply(
        state,
        &Event::UnitWounded {
            player: B,
            unit: golems,
            wounds: 1,
        },
    );
    let state = b_units_ranged(state, &[(crossbowmen, 1)]);
    let state = black(
        &token(
            &drawn(&state, A, spell(Spell::FlameWall)),
            A,
            BasicColor::Red,
        ),
        A,
    );
    let wave = plain(&state, spell(Spell::FlameWall), true, 1).expect("Déluge de flammes");
    let state = act(&state, wave);
    let block = view(&state, A).duel.and_then(|duel| duel.block_in_progress);
    assert_eq!(block.map(|block| block.total), Some(13));
}

// C20 — carte *Lost Legion* ; D4 : Endurance givrée renforcée, +1 par mana payé par l'attaquant.
#[test]
fn cold_toughness_counts_attacker_mana() {
    let fire_golems = unit(Unit::FireGolems);
    let toughness = CardId::new(DeedCard::Basic(arcanum_core::BasicAction::ColdToughness), 1);
    let state = with_units(&duel_on(PLAIN, true), A, &[fire_golems]);
    let state = token(&melee(state), A, BasicColor::Red);
    let (state, versatility) = given(&state, A, arcanum_core::BasicAction::BattleVersatility);
    let state = played(&state, versatility, true, 0);
    let state = activate(&token(&state, A, BasicColor::Red), fire_golems, 1);
    let state = act(&state, Action::DeclareDuelAttack);
    assert_eq!(picker(&state), B);
    let state = token(&drawn(&state, B, toughness), B, BasicColor::Blue);
    let state = played(&state, toughness, true, 0);
    let block = view(&state, B).duel.and_then(|duel| duel.block_in_progress);
    assert_eq!(block.map(|block| block.total), Some(7));
}

// --- Vue ---

// C27 — information publique : l'armure réduite des unités, la part annulée de l'attaque, le
// coût des cibles.
#[test]
fn view_shows_unit_changes() {
    let crossbowmen = unit(Unit::UtemCrossbowmen);
    let state = with_units(&duel_on(PLAIN, true), B, &[crossbowmen]);
    let state = b_ranged_with(state, &[(crossbowmen, 1)]);
    let state = token(
        &drawn(&state, A, spell(Spell::Whirlwind)),
        A,
        BasicColor::White,
    );
    let state = token(
        &drawn(&state, A, spell(Spell::Tremor)),
        A,
        BasicColor::Green,
    );
    let whirlwind =
        against(&state, spell(Spell::Whirlwind), false, 0, &[crossbowmen]).expect("Tourbillon");
    let state = act(&state, whirlwind);
    let tremor = against(&state, spell(Spell::Tremor), false, 0, &[crossbowmen])
        .expect("Secousse en parant");
    let state = act(&state, tremor);
    for player in [A, B] {
        let duel = view(&state, player).duel.expect("le combat");
        let seen = duel
            .units
            .iter()
            .find(|seen| seen.owner == B && seen.unit == crossbowmen)
            .expect("les Arbalétriers de B");
        assert_eq!((seen.armor, seen.printed_armor), (1, 4));
        assert_eq!(
            seen.changes.as_ref().map(|changes| changes.armor_reduction),
            Some(3)
        );
        assert_eq!(
            duel.contributions,
            vec![arcanum_core::DuelContribution {
                unit: crossbowmen,
                points: physical(2),
                cancelled: true,
            }]
        );
    }
}
