//! Scénarios du fil 1 de la spec #277 (ergonomie du combat contre les monstres) : l'attaque ou la
//! parade ouverte par la première carte contre un seul ennemi, et les champs de vue de
//! l'assignation et de la victoire.

use arcanum_core::{
    Action, BasicAction, BoostTarget, CardId, CardPlay, CombatPhase, DamagePreview, DamageTarget,
    Enemy, EnemyToken, Event, GameState, HeroDamagePreview, InProgress, ManaPayment,
    UndamageableReason, UndamageableUnit, Unit, UnitCard, apply, legal_actions, view,
};

mod arene;
use arene::*;

use BasicAction::*;

// --- Outils ---

fn peasants() -> UnitCard {
    UnitCard::new(Unit::Peasants, 1)
}

fn guardian_golems() -> UnitCard {
    UnitCard::new(Unit::GuardianGolems, 1)
}

fn utem_guardsmen() -> UnitCard {
    UnitCard::new(Unit::UtemGuardsmen, 1)
}

/// Les Rôdeurs seuls sur les orques ②, défiés depuis le village.
fn fight_prowlers_with(hand: &[CardId]) -> GameState {
    fight(VILLAGE, hand, &[(prowlers(), ORCS_2)], &[ORCS_2])
}

/// Les Rôdeurs sur les orques ② et les Creuseurs sur la colline, tous deux défiés.
fn fight_both_with(hand: &[CardId]) -> GameState {
    let placed = [(prowlers(), ORCS_2), (diggers(), HILL)];
    fight(PLAIN_W, hand, &placed, &[ORCS_2, HILL])
}

fn attack_declared(targets: &[EnemyToken]) -> Event {
    Event::AttackDeclared {
        player: SOLO,
        targets: targets.to_vec(),
    }
}

fn in_progress(state: &GameState) -> Option<InProgress> {
    state
        .combat(SOLO)
        .and_then(|combat| combat.in_progress.clone())
}

fn total(state: &GameState) -> Option<u32> {
    state
        .combat(SOLO)
        .and_then(|combat| combat.in_progress_total())
}

/// Concentration renforcée (dé vert) sur l'option `option` de Rage.
fn boost_rage(concentration: CardId, rage: CardId) -> Action {
    Action::PlayCard {
        card: concentration,
        play: CardPlay::Strong {
            gain: None,
            extra_mana: None,
            option: 0,
            discard: None,
            mana: ManaPayment::Die(GREEN_DIE),
            set_dice: [None, None],
            with: Some(BoostTarget {
                card: rage,
                option: 0,
                discard: None,
                set_dice: [None, None],
            }),
        },
    }
}

fn activate(unit: UnitCard, ability: u8, option: u8) -> Action {
    Action::ActivateUnit {
        enemy: None,
        unit,
        ability,
        option,
        mana: Vec::new(),
        target: None,
        leadership: false,
    }
}

/// Combat engagé contre `enemy` sur les orques ②, avec ces unités et ce niveau.
fn fighting_with_units(enemy: EnemyToken, owned: &[UnitCard], level: u8) -> GameState {
    let state = Units {
        owned: owned.to_vec(),
        placed: vec![(enemy, ORCS_2)],
        level,
        ..Units::default()
    }
    .state();
    let state = done(&state, challenge(ORCS_2));
    done(&state, Action::StartCombat)
}

fn wounded(state: GameState, unit: UnitCard) -> GameState {
    apply(
        state,
        &Event::UnitWounded {
            player: SOLO,
            unit,
            wounds: 1,
        },
    )
}

/// Sans parer : la phase d'assignation des dégâts.
fn to_damage(state: &GameState) -> GameState {
    let state = done(state, Action::NextCombatPhase);
    let state = done(&state, Action::NextCombatPhase);
    assert_eq!(current_phase(&state), Some(CombatPhase::AssignDamage));
    state
}

fn assign(enemy: EnemyToken, to: DamageTarget) -> Action {
    Action::AssignDamage { enemy, to }
}

fn preview(state: &GameState, enemy: EnemyToken, to: DamageTarget) -> DamagePreview {
    view(state, SOLO)
        .damage_previews
        .into_iter()
        .find(|preview| preview.enemy == enemy && preview.to == to)
        .unwrap_or_else(|| panic!("pas d'aperçu pour {to:?}"))
}

/// L'aperçu tel que le donnent les événements de l'assignation jouée (C8 : « égal à ce que produit
/// l'action ») : on lit les événements de cet ennemi, puis ce qui reste à assigner une fois
/// appliqués.
fn outcome(state: &GameState, enemy: EnemyToken, to: DamageTarget) -> DamagePreview {
    let events = events_of(state, &assign(enemy, to));
    let mut seen = DamagePreview {
        enemy,
        to,
        unit_wounds: 0,
        unit_destroyed: false,
        left: 0,
        hero: None,
    };
    for event in &events {
        match event {
            Event::DamageAssignedToUnit { wounds, .. } => seen.unit_wounds = *wounds,
            Event::UnitDestroyed { .. } => seen.unit_destroyed = true,
            Event::WoundsTaken {
                enemy: other,
                wounds,
                ..
            } if *other == enemy => {
                seen.hero.get_or_insert_default().wounds = wounds.len() as u32;
            }
            Event::PoisonWoundsDiscarded {
                enemy: other,
                wounds,
                ..
            } if *other == enemy => {
                seen.hero.get_or_insert_default().poison = wounds.len() as u32;
            }
            Event::HandParalyzed { .. } => seen.hero.get_or_insert_default().paralyzed = true,
            Event::KnockedOut { .. } => seen.hero.get_or_insert_default().knocked_out = true,
            _ => {}
        }
    }
    let after = events.iter().fold(state.clone(), apply);
    seen.left = after
        .combat(SOLO)
        .and_then(|combat| combat.assigning)
        .filter(|(token, _)| *token == enemy)
        .map_or(0, |(_, left)| left);
    seen
}

// --- Ouverture implicite ---

// Spec #277 C1
#[test]
fn playing_an_attack_card_opens_the_attack_on_the_only_enemy() {
    // MKUE p. 10, *Attack Phase* 1 : l'attaque est toujours déclarée avant sa première carte ;
    // le moteur la déclare lui-même quand elle ne peut viser que les Rôdeurs.
    let rage = card(Rage, 1);
    let state = to_attack_phase(&fight_prowlers_with(&[rage]));
    assert_eq!(in_progress(&state), None);
    let prowlers = foe(&state, ORCS_2);
    assert!(legal_actions(&state, SOLO).contains(&option(rage, 0)));
    let events = events_of(&state, &option(rage, 0));
    assert_eq!(events[0], attack_declared(&[prowlers]));
    assert!(
        events[1..]
            .iter()
            .any(|event| matches!(event, Event::CardPlayed { card, .. } if *card == rage)),
        "{events:?}"
    );
    let after = done(&state, option(rage, 0));
    assert_eq!(total(&after), Some(2));
    // De côté : Attaque 1.
    let after = done(&state, sideways_attack(rage));
    assert_eq!(
        after.combat(SOLO).map(|c| c.in_progress.is_some()),
        Some(true)
    );
    assert_eq!(total(&after), Some(1));
}

// Spec #277 C2
#[test]
fn ranged_card_opens_the_ranged_attack() {
    // MKUE p. 9, *Ranged and Siege Attack Phase* 3 et 3.b : à distance, seulement l'attaque à
    // distance ou de siège, jamais une carte de côté.
    let (rage, swiftness) = (card(Rage, 1), card(Swiftness, 1));
    let state = fight_prowlers_with(&[rage, swiftness]);
    assert_eq!(current_phase(&state), Some(CombatPhase::RangedAndSiege));
    let events = events_of(&state, &strong(swiftness, WHITE_DIE));
    assert_eq!(events[0], attack_declared(&[foe(&state, ORCS_2)]));
    assert_eq!(total(&done(&state, strong(swiftness, WHITE_DIE))), Some(3));
    refused(&state, option(rage, 0));
    refused(&state, sideways_attack(rage));
}

// Spec #277 C3
#[test]
fn mana_card_opens_nothing_boost_on_attack_does() {
    // MKUE p. 8, 6 : le mana se gagne dans toutes les phases, sans attaque.
    let (concentration, rage) = (card(Concentration, 1), card(Rage, 1));
    let state = to_attack_phase(&fight_prowlers_with(&[concentration, rage]));
    let events = events_of(&state, &basic(concentration));
    assert!(
        events
            .iter()
            .all(|event| !matches!(event, Event::AttackDeclared { .. })),
        "{events:?}"
    );
    assert_eq!(in_progress(&done(&state, basic(concentration))), None);
    // Concentration renforcée sur Rage : Attaque 4 + 2, l'attaque ouverte.
    let boost = boost_rage(concentration, rage);
    let events = events_of(&state, &boost);
    assert_eq!(events[0], attack_declared(&[foe(&state, ORCS_2)]));
    assert_eq!(total(&done(&state, boost)), Some(6));
}

// Spec #277 C4
#[test]
fn playing_a_block_card_opens_the_block_on_the_only_attacker() {
    // MKUE p. 9, *Block Phase* 3 : une parade vise un seul ennemi (décision Q2).
    let rage = card(Rage, 1);
    let state = to_block_phase(&fight_prowlers_with(&[rage]));
    let only = foe(&state, ORCS_2);
    let events = events_of(&state, &option(rage, 1));
    assert_eq!(
        events[0],
        Event::BlockDeclared {
            player: SOLO,
            target: only,
        }
    );
    assert_eq!(total(&done(&state, option(rage, 1))), Some(2));
    // Deux ennemis, les Rôdeurs déjà parés : la Parade vise les Chevaucheurs de loups.
    let (determination, rage) = (card(Determination, 1), card(Rage, 1));
    let placed = [(prowlers(), ORCS_2), (wolf_riders(), HILL)];
    let state = to_block_phase(&fight(
        PLAIN_W,
        &[determination, rage],
        &placed,
        &[ORCS_2, HILL],
    ));
    // Deux parades possibles : la carte n'ouvre rien.
    refused(&state, option(rage, 1));
    let state = done(&state, declare_block(foe(&state, ORCS_2)));
    let state = done(&state, strong(determination, BLUE_DIE));
    let state = done(&state, Action::ResolveBlock);
    let events = events_of(&state, &option(rage, 1));
    assert_eq!(
        events[0],
        Event::BlockDeclared {
            player: SOLO,
            target: foe(&state, HILL),
        }
    );
}

// Spec #277 C5
#[test]
fn unit_ability_opens_the_attack() {
    // Spec 042 : « Attaque ou Parade 2 » des Paysans, option Attaque, comme une carte.
    let state = skip_to_attack_phase(&fighting_with_units(prowlers(), &[peasants()], 1));
    let events = events_of(&state, &activate(peasants(), 0, 0));
    assert_eq!(events[0], attack_declared(&[foe(&state, ORCS_2)]));
    assert_eq!(total(&done(&state, activate(peasants(), 0, 0))), Some(2));
}

// Spec #277 C6
#[test]
fn several_possible_targets_need_a_declared_attack() {
    // MKUE p. 9, *Ranged and Siege Attack Phase* 2 : il faut d'abord choisir les cibles.
    let rage = card(Rage, 1);
    let state = skip_to_attack_phase(&fight_both_with(&[rage]));
    assert_eq!(attack_targets(&state).len(), 3);
    refused(&state, option(rage, 0));
    refused(&state, sideways_attack(rage));
    // Les Creuseurs vaincus, une seule cible : la carte ouvre l'attaque sur les Rôdeurs.
    let state = apply(
        state.clone(),
        &Event::EnemiesDefeated {
            player: SOLO,
            enemies: vec![foe(&state, HILL)],
            fame: 2,
        },
    );
    let events = events_of(&state, &option(rage, 0));
    assert_eq!(events[0], attack_declared(&[foe(&state, ORCS_2)]));
}

// Spec #277 C7
#[test]
fn undo_closes_the_attack_the_card_opened() {
    // Spec 024 : la carte et la déclaration qu'elle a faite s'annulent ensemble.
    let rage = card(Rage, 1);
    let (mut runner, puppet) = runner(arena_events(VILLAGE, &[rage], &[(prowlers(), ORCS_2)], &[]));
    // Seul ennemi défié : le combat s'engage seul.
    play(&mut runner, &puppet, challenge(ORCS_2));
    play(&mut runner, &puppet, Action::NextCombatPhase);
    play(&mut runner, &puppet, Action::NextCombatPhase);
    assert_eq!(current_phase(runner.state()), Some(CombatPhase::Attack));
    play(&mut runner, &puppet, option(rage, 0));
    assert!(in_progress(runner.state()).is_some());
    assert_eq!(runner.undo(), Ok(()));
    assert_eq!(in_progress(runner.state()), None);
    assert!(legal_actions(runner.state(), SOLO).contains(&Action::EndCombat));
}

// --- Vue ---

/// Partie `unites` : Arythea niveau 3, Paysans disponibles, Golems gardiens blessés ; les
/// dégâts des Rôdeurs à assigner.
fn assigning_prowlers() -> GameState {
    let state = fighting_with_units(prowlers(), &[peasants(), guardian_golems()], 3);
    to_damage(&wounded(state, guardian_golems()))
}

// Spec #277 C8
#[test]
fn damage_preview_matches_the_assignment() {
    // MKUE p. 9, *Assign Damage Phase* 4.a et 5.a.
    let state = assigning_prowlers();
    let prowlers = foe(&state, ORCS_2);
    let previews = view(&state, SOLO).damage_previews;
    assert_eq!(previews.len(), 2, "{previews:?}");
    let on_peasants = DamageTarget::Unit(peasants());
    assert_eq!(
        preview(&state, prowlers, on_peasants),
        DamagePreview {
            enemy: prowlers,
            to: on_peasants,
            unit_wounds: 1,
            unit_destroyed: false,
            left: 0,
            hero: Some(HeroDamagePreview {
                wounds: 1,
                ..HeroDamagePreview::default()
            }),
        }
    );
    assert_eq!(
        preview(&state, prowlers, DamageTarget::Hero).hero,
        Some(HeroDamagePreview {
            wounds: 2,
            ..HeroDamagePreview::default()
        })
    );
    for preview in previews {
        assert_eq!(preview, outcome(&state, preview.enemy, preview.to));
    }
}

// Spec #277 C9
#[test]
fn undamageable_units_say_why() {
    // MKUE p. 9, *Assign Damage Phase* 4.
    let state = assigning_prowlers();
    assert_eq!(
        view(&state, SOLO).undamageable_units,
        vec![UndamageableUnit {
            unit: guardian_golems(),
            reason: UndamageableReason::Wounded,
        }]
    );
    // Au cœur du combat (spec 053) : aucune unité ce tour.
    let into_the_heat = advanced(arcanum_core::AdvancedAction::IntoTheHeat);
    let state = Units {
        owned: vec![peasants(), guardian_golems()],
        placed: vec![(prowlers(), ORCS_2)],
        hand: vec![into_the_heat],
        ..Units::default()
    }
    .state();
    let state = done(&state, challenge(ORCS_2));
    let state = done(&state, Action::StartCombat);
    let state = done(&state, basic(into_the_heat));
    assert_eq!(
        view(&state, SOLO).undamageable_units,
        [peasants(), guardian_golems()]
            .map(|unit| UndamageableUnit {
                unit,
                reason: UndamageableReason::NoDamageThisTurn,
            })
            .to_vec()
    );
}

// Spec #277 C10
#[test]
fn combat_fame_adds_the_defeated_enemies() {
    // MKUE p. 9, *Ranged and Siege Attack Phase* 5.b.
    let state = fight_both_with(&[]);
    let fame = |state: &GameState| state.combat(SOLO).map(|combat| combat.fame);
    assert_eq!(fame(&state), Some(0));
    let state = apply(
        state.clone(),
        &Event::EnemiesDefeated {
            player: SOLO,
            enemies: vec![foe(&state, ORCS_2)],
            fame: 2,
        },
    );
    assert_eq!(fame(&state), Some(2));
    // Détruit par un sort (spec 054).
    let state = apply(
        state.clone(),
        &Event::EnemyDestroyed {
            player: SOLO,
            enemy: foe(&state, HILL),
        },
    );
    assert_eq!(fame(&state), Some(4));
}

// Spec #277 C11
#[test]
fn damage_preview_variants() {
    // MKUE p. 9, 4.b ; p. 10, 6.
    // Golems gardiens sains, résistants au physique, contre les 3 dégâts des Creuseurs.
    let state = to_damage(&fighting_with_units(diggers(), &[guardian_golems()], 1));
    let on_golems = DamageTarget::Unit(guardian_golems());
    let seen = preview(&state, foe(&state, ORCS_2), on_golems);
    assert_eq!((seen.unit_wounds, seen.left, seen.hero), (0, 0, None));
    assert_eq!(seen, outcome(&state, foe(&state, ORCS_2), on_golems));
    // Toxique : 2 Blessures à l'unité ; au héros, autant dans la défausse.
    let hags = token(Enemy::CursedHags, 1);
    let state = to_damage(&fighting_with_units(hags, &[peasants()], 1));
    let on_peasants = DamageTarget::Unit(peasants());
    let seen = preview(&state, hags, on_peasants);
    assert_eq!(seen.unit_wounds, 2);
    assert_eq!(seen, outcome(&state, hags, on_peasants));
    let seen = preview(&state, hags, DamageTarget::Hero);
    assert_eq!(seen.hero.map(|hero| hero.poison), Some(2));
    assert_eq!(seen, outcome(&state, hags, DamageTarget::Hero));
    // Paralysant : l'unité détruite, 3 dégâts restent ; au héros, la main défaussée.
    let medusa = token(Enemy::Medusa, 1);
    let state = to_damage(&fighting_with_units(
        medusa,
        &[peasants(), utem_guardsmen()],
        1,
    ));
    let seen = preview(&state, medusa, on_peasants);
    assert!(seen.unit_destroyed);
    assert_eq!(seen.left, 3);
    assert_eq!(seen, outcome(&state, medusa, on_peasants));
    let seen = preview(&state, medusa, DamageTarget::Hero);
    assert_eq!(seen.hero.map(|hero| hero.paralyzed), Some(true));
    assert_eq!(seen, outcome(&state, medusa, DamageTarget::Hero));
    // Assommé : 9 dégâts de feu contre l'armure 2, 5 Blessures pour une limite de main de 5.
    let dragon = fire_dragon();
    let state = to_damage(&fighting_with_units(dragon, &[peasants()], 1));
    let seen = preview(&state, dragon, DamageTarget::Hero);
    assert_eq!(seen.hero.map(|hero| hero.knocked_out), Some(true));
    assert_eq!(seen, outcome(&state, dragon, DamageTarget::Hero));
}
