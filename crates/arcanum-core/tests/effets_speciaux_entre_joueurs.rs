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
