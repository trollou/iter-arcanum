//! Spec #277, fils 2 et 3 : barre d'action, étapes, bouton principal et ciblage du combat contre
//! les monstres ; assignation, coups reçus, victoire et parade (fil 3). Sur `combat_screen` et
//! `GameSession`, sans fenêtre (ADR 0006).

use arcanum_core::{
    Action, AttackKind, BasicAction, CardId, CombatRecord, DamageTarget, DeedCard, Element,
    EnemyToken, Event, GameState, InProgress, UndoStatus, Unit, UnitCard, apply, legal_actions,
    view,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    Button, CombatChoice, CombatScreen, Command, GameSession, Icon, Shortcut, StepState,
    attack_icon, block_icon, combat_screen, primary_armed, repository_assets_dir, struck_enemies,
    wound_flights,
};
use eframe::egui::{Rect, pos2};

mod support;

#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;
use arene::*;

use support::{play, session_of};

use BasicAction::*;

fn french() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("fr".into()),
    )
    .expect("fr.json du dépôt")
}

/// Rôdeurs sur les orques ②, Creuseurs (fortifiés) sur la plaine voisine du village.
fn both() -> [(EnemyToken, arcanum_core::Hex); 2] {
    [(prowlers(), ORCS_2), (diggers(), PLAIN_SW)]
}

fn hand() -> Vec<CardId> {
    vec![
        card(March, 1),
        card(Rage, 1),
        card(Rage, 2),
        card(Promise, 1),
    ]
}

/// Les deux ennemis défiés depuis le village, phase d'attaque à distance.
fn fighting_both() -> GameState {
    fight(VILLAGE, &hand(), &both(), &[ORCS_2, PLAIN_SW])
}

/// Les Rôdeurs seuls défiés, phase d'attaque à distance.
fn fighting_prowlers() -> GameState {
    fight(VILLAGE, &hand(), &both(), &[ORCS_2])
}

fn shown(state: &GameState, catalog: &Catalog) -> CombatScreen {
    let legal = legal_actions(state, SOLO);
    combat_screen(
        &view(state, SOLO),
        &legal,
        &CombatChoice::default(),
        UndoStatus::Possible,
        catalog,
    )
    .expect("écran de combat")
}

/// L'action que joue la commande, qui doit être `Command::Play`.
fn played(state: &GameState, command: Option<Command>) -> Action {
    let Some(Command::Play(index)) = command else {
        panic!("le bouton joue une action légale : {command:?}");
    };
    legal_actions(state, SOLO)[index].clone()
}

fn primary_label(screen: &CombatScreen) -> Option<&str> {
    screen.primary.as_ref().map(|button| button.label.as_str())
}

fn primary_action(state: &GameState, screen: &CombatScreen) -> Action {
    played(
        state,
        screen.primary.as_ref().and_then(|button| button.command),
    )
}

/// Les cibles de l'attaque en cours, vides sans attaque.
fn attack_targets_of(session: &GameSession) -> Vec<EnemyToken> {
    match session.view().combat.and_then(|combat| combat.in_progress) {
        Some(InProgress::Attack { targets, .. }) => targets,
        _ => Vec::new(),
    }
}

fn session_events() -> Vec<Event> {
    arena_events(VILLAGE, &hand(), &both(), &[])
}

// Spec #277 C12 — #M4
#[test]
fn combat_steps_have_short_labels() {
    let screen = shown(&fighting_both(), &french());
    let steps: Vec<(&str, StepState)> = screen
        .phases
        .iter()
        .map(|step| (step.label.as_str(), step.state))
        .collect();
    assert_eq!(
        steps,
        [
            ("Distance et siège", StepState::Current),
            ("Parade", StepState::Upcoming),
            ("Dégâts", StepState::Upcoming),
            ("Attaque", StepState::Upcoming),
            ("Fin du combat", StepState::Upcoming),
        ]
    );
}

// Spec #277 C13 — P2 ; MKUE p. 9, *Assign Damage Phase* 5.b (coût de ne rien parer)
#[test]
fn only_the_next_step_is_clickable() {
    let catalog = french();
    let state = fighting_both();
    let screen = shown(&state, &catalog);
    let primary = screen.primary.as_ref().and_then(|button| button.command);
    assert!(primary.is_some());
    let commands: Vec<Option<Command>> = screen.phases.iter().map(|step| step.command).collect();
    assert_eq!(commands, [None, primary, None, None, None]);
    assert_eq!(
        screen.phases[1].tooltip.as_deref(),
        Some("Ensuite, ils attaquent : Rôdeurs, Creuseurs")
    );

    // Parade : ce que coûte de ne rien parer, tout au héros (Arythea niveau 1, armure 2) :
    // Rôdeurs 4 (2 Blessures) et Creuseurs 3 (2 Blessures).
    let state = done(&state, Action::NextCombatPhase);
    let screen = shown(&state, &catalog);
    assert_eq!(
        screen.phases[2].tooltip.as_deref(),
        Some("Sans parade : 7 dégât(s), 4 Blessure(s)")
    );
    assert!(screen.phases[2].command.is_some());

    // Attaque (dégâts automatiques sans unité) : « Fin du combat » nomme les ennemis non vaincus.
    let state = done(&state, Action::NextCombatPhase);
    let screen = shown(&state, &catalog);
    assert_eq!(primary_action(&state, &screen), Action::EndCombat);
    let end = &screen.phases[4];
    assert_eq!(
        end.command,
        screen.primary.as_ref().and_then(|button| button.command)
    );
    assert_eq!(
        end.tooltip.as_deref(),
        Some("Non vaincus : Rôdeurs, Creuseurs")
    );
    assert!(screen.phases[..4].iter().all(|step| step.command.is_none()));
}

// Spec #277 C14 — #M1
#[test]
fn next_step_is_locked_during_an_attack() {
    let catalog = french();
    // Parade déclarée contre les Rôdeurs : l'étape « Dégâts » est verrouillée.
    let state = done(&fighting_both(), Action::NextCombatPhase);
    let state = done(&state, declare_block(foe(&state, ORCS_2)));
    let screen = shown(&state, &catalog);
    assert_eq!(screen.phases[2].command, None);
    assert_eq!(
        screen.phases[2].tooltip.as_deref(),
        Some("Validez ou annulez la parade en cours")
    );

    // Attaque déclarée : « Fin du combat » est verrouillée.
    let state = to_attack_phase(&fighting_prowlers());
    let state = done(&state, declare(&[foe(&state, ORCS_2)]));
    let screen = shown(&state, &catalog);
    assert_eq!(screen.phases[4].command, None);
    assert_eq!(
        screen.phases[4].tooltip.as_deref(),
        Some("Validez ou annulez l'attaque en cours")
    );
}

// Spec #277 C15 et C22 — P1
#[test]
fn primary_button_says_what_it_does() {
    let catalog = french();
    let state = fighting_prowlers();
    let screen = shown(&state, &catalog);
    assert_eq!(primary_label(&screen), Some("Passer à la parade"));
    assert_eq!(primary_action(&state, &screen), Action::NextCombatPhase);

    // Parade, Rôdeurs non parés : « Ne pas parer ».
    let state = done(&state, Action::NextCombatPhase);
    let screen = shown(&state, &catalog);
    assert_eq!(primary_label(&screen), Some("Ne pas parer"));
    assert_eq!(primary_action(&state, &screen), Action::NextCombatPhase);

    // Deux Rage en Parade 2 : 4 contre l'attaque 4, « Valider la parade » (MKUE p. 9, *Block
    // Phase* 5).
    let state = done(&state, option(card(Rage, 1), 1));
    let state = done(&state, option(card(Rage, 2), 1));
    let screen = shown(&state, &catalog);
    assert_eq!(primary_label(&screen), Some("Valider la parade"));
    assert_eq!(primary_action(&state, &screen), Action::ResolveBlock);
    assert_eq!(screen.cancel, None);

    // Tout est paré : « Passer à l'attaque ».
    let state = done(&state, Action::ResolveBlock);
    let screen = shown(&state, &catalog);
    assert_eq!(primary_label(&screen), Some("Passer à l'attaque"));

    // Phase d'attaque : « Fin du combat » ; Marche de côté (Attaque 1) ouvre une attaque
    // insuffisante : « Valider l'attaque » grisé, « Annuler » à côté (C22).
    let state = done(&state, Action::NextCombatPhase);
    let screen = shown(&state, &catalog);
    assert_eq!(primary_label(&screen), Some("Fin du combat"));
    assert_eq!(primary_action(&state, &screen), Action::EndCombat);
    let state = done(&state, sideways_attack(card(March, 1)));
    let screen = shown(&state, &catalog);
    let primary = screen.primary.as_ref().expect("bouton principal");
    assert_eq!(primary.label, "Valider l'attaque");
    assert_eq!(primary.command, None);
    assert_eq!(
        screen
            .cancel
            .as_ref()
            .map(|button: &Button| (button.label.as_str(), button.command)),
        Some(("Annuler", Command::CancelAttack))
    );
}

// Spec #277 C16 — #C6 ; docs/raccourcis.md
#[test]
fn enter_triggers_the_primary_button() {
    let catalog = french();
    let mut session = session_of(session_events());
    play(&mut session, &Action::Challenge { enemy: ORCS_2 });
    play(&mut session, &Action::StartCombat);
    let phase = |session: &GameSession| session.view().combat.map(|combat| combat.phase);
    let enter = |session: &mut GameSession| {
        session.shortcut(Shortcut::Confirm);
        session.run_frame();
    };
    // « Passer à la parade », puis « Ne pas parer » : les Rôdeurs frappent, la phase des dégâts
    // est automatique sans unité.
    enter(&mut session);
    assert_eq!(phase(&session), Some(arcanum_core::CombatPhase::Block));
    enter(&mut session);
    assert_eq!(phase(&session), Some(arcanum_core::CombatPhase::Attack));
    let screen = session.combat_screen(&catalog).expect("écran de combat");
    assert_eq!(primary_label(&screen), Some("Fin du combat"));

    // Attaque insuffisante : Entrée ne fait rien, Échap l'annule.
    play(&mut session, &sideways_attack(card(March, 1)));
    enter(&mut session);
    assert!(
        session
            .view()
            .combat
            .is_some_and(|combat| combat.in_progress.is_some())
    );
    session.shortcut(Shortcut::Cancel);
    session.run_frame();
    assert!(
        session
            .view()
            .combat
            .is_some_and(|combat| combat.in_progress.is_none())
    );
}

// Spec #277 C17 — #C1
#[test]
fn primary_button_ignores_a_double_click() {
    assert!(!primary_armed(10.0, 10.0));
    assert!(!primary_armed(10.0, 10.3));
    assert!(primary_armed(10.0, 10.5));
    assert!(primary_armed(10.0, 12.0));
}

// Spec #277 C18 — #M1, P5 ; MKUE p. 10, *Attack Phase* 1
#[test]
fn no_attack_button_a_card_opens_the_attack() {
    let catalog = french();
    // Phase à distance sans carte d'attaque à distance : rien ne s'ouvre.
    let state = fighting_prowlers();
    let screen = shown(&state, &catalog);
    assert_eq!(screen.in_progress, None);
    assert_eq!(primary_label(&screen), Some("Passer à la parade"));
    assert!(!legal_actions(&state, SOLO).contains(&option(card(Rage, 1), 0)));

    // Phase d'attaque : Rage en Attaque 2 ouvre l'attaque, la barre la montre.
    let state = to_attack_phase(&state);
    assert!(legal_actions(&state, SOLO).contains(&option(card(Rage, 1), 0)));
    let state = done(&state, option(card(Rage, 1), 0));
    let screen = shown(&state, &catalog);
    let panel = screen.in_progress.as_ref().expect("attaque en cours");
    assert_eq!(panel.cards, ["Rage"]);
    assert_eq!(panel.total.value, "2 / 3");
    assert!(screen.enemies[0].targeted);
    assert_eq!(primary_label(&screen), Some("Valider l'attaque"));
}

// Spec #277 C19 — P5, #C5 ; MKUE p. 10, *Attack Phase* 1
#[test]
fn clicking_enemy_cards_chooses_the_targets() {
    let catalog = french();
    let mut session = session_of(session_events());
    play(&mut session, &Action::Challenge { enemy: ORCS_2 });
    // Plus personne à défier : le combat s'engage seul.
    play(&mut session, &Action::Challenge { enemy: PLAIN_SW });
    // Phase d'attaque, dégâts reçus automatiquement.
    play(&mut session, &Action::NextCombatPhase);
    play(&mut session, &Action::NextCombatPhase);
    let screen = |session: &GameSession| session.combat_screen(&catalog).expect("écran");
    let rodeurs = screen(&session).enemies[0].token;
    let creuseurs = screen(&session).enemies[1].token;
    let toggle = |session: &GameSession, index: usize| {
        screen(session).enemies[index]
            .toggle
            .clone()
            .expect("carte d'ennemi cliquable")
    };
    let click = |session: &mut GameSession, index: usize| {
        let command = toggle(session, index).command.expect("commande");
        session.command(command);
        session.run_frame();
    };

    // Sans attaque en cours : chaque carte cible son ennemi.
    assert_eq!(toggle(&session, 0).label, "Cibler Rôdeurs");
    assert_eq!(
        toggle(&session, 0).command,
        Some(Command::ToggleTarget(rodeurs))
    );
    click(&mut session, 0);
    assert_eq!(attack_targets_of(&session), [rodeurs]);
    assert!(screen(&session).enemies[0].targeted);
    assert!(!screen(&session).enemies[1].targeted);
    assert_eq!(toggle(&session, 0).label, "Retirer Rôdeurs de l'attaque");
    assert_eq!(toggle(&session, 1).label, "Cibler Creuseurs");

    // Un autre ennemi : l'attaque vise les deux, dans l'ordre du combat.
    click(&mut session, 1);
    assert_eq!(attack_targets_of(&session), [rodeurs, creuseurs]);
    // Recliquer un ennemi ciblé le retire ; sans cible, plus d'attaque.
    click(&mut session, 0);
    assert_eq!(attack_targets_of(&session), [creuseurs]);
    click(&mut session, 1);
    assert!(attack_targets_of(&session).is_empty());
    assert!(
        session
            .view()
            .combat
            .is_some_and(|combat| combat.in_progress.is_none())
    );

    // Une carte jouée : les cibles ne changent plus qu'en annulant.
    click(&mut session, 0);
    play(&mut session, &sideways_attack(card(March, 1)));
    let locked = toggle(&session, 1);
    assert_eq!(locked.command, None);
    assert_eq!(locked.label, "Annulez l'attaque pour changer de cibles");
}

// Spec #277 C20 — P1
#[test]
fn hint_names_the_only_enemy() {
    let catalog = french();
    let hint = |state: &GameState| shown(state, &catalog).hint;
    let state = fighting_prowlers();
    assert_eq!(
        hint(&state).as_deref(),
        Some("Rôdeurs : jouez une attaque à distance ou de siège, ou passez à la parade.")
    );
    let state = done(&state, Action::NextCombatPhase);
    assert_eq!(
        hint(&state).as_deref(),
        Some("Rôdeurs : jouez des cartes de Parade, ou ne parez pas.")
    );
    let state = done(&state, Action::NextCombatPhase);
    assert_eq!(
        hint(&state).as_deref(),
        Some("Rôdeurs : jouez des cartes d'Attaque, ou finissez le combat.")
    );

    // Contre plusieurs ennemis : cliquer les cibles.
    let state = fighting_both();
    assert_eq!(
        hint(&state).as_deref(),
        Some("Cliquez les ennemis à attaquer à distance ou de siège, ou passez à la parade.")
    );
    let state = to_attack_phase(&state);
    assert_eq!(
        hint(&state).as_deref(),
        Some("Cliquez les ennemis à attaquer, puis jouez des cartes d'Attaque.")
    );
}

// Spec #277 C21 — #C8
#[test]
fn in_progress_says_the_armor_to_reach() {
    let catalog = french();
    let state = to_attack_phase(&fighting_prowlers());
    let state = done(&state, sideways_attack(card(March, 1)));
    let screen = shown(&state, &catalog);
    let panel = screen.in_progress.as_ref().expect("attaque en cours");
    assert_eq!(panel.needed.as_deref(), Some("Rôdeurs : armure 3"));
    assert_eq!(panel.total.value, "1 / 3");

    // Deux cibles : la somme des armures, gardée.
    let state = to_attack_phase(&fighting_both());
    let state = done(
        &state,
        declare(&[foe(&state, ORCS_2), foe(&state, PLAIN_SW)]),
    );
    let screen = shown(&state, &catalog);
    let panel = screen.in_progress.as_ref().expect("attaque en cours");
    assert_eq!(
        panel.needed.as_deref(),
        Some("Il faut la somme des armures : 3 + 3 = 6")
    );

    // Assez : plus rien ne manque.
    let state = done(&state, option(card(Rage, 1), 0));
    let state = done(&state, option(card(Rage, 2), 0));
    let state = done(&state, sideways_attack(card(March, 1)));
    let state = done(&state, sideways_attack(card(Promise, 1)));
    let screen = shown(&state, &catalog);
    let panel = screen.in_progress.as_ref().expect("attaque en cours");
    assert_eq!(panel.total.value, "6 / 6");
}

// Spec #277 C25
#[test]
fn ranged_explanation_says_to_move_on_to_blocking() {
    let text = french().text("tutorial.explain.combat_ranged");
    assert!(
        text.ends_with("Rien à faire ? Passez à la parade."),
        "{text}"
    );
}

// --- Fil 3 : assignation, coups reçus, victoire, parade ---

fn peasants() -> UnitCard {
    UnitCard::new(Unit::Peasants, 1)
}

fn guardian_golems() -> UnitCard {
    UnitCard::new(Unit::GuardianGolems, 1)
}

/// Partie `unites` : Arythea niveau 3 (armure 3), Paysans disponibles, Golems gardiens blessés ;
/// les 4 dégâts des Rôdeurs à assigner.
fn assigning_prowlers() -> GameState {
    let state = Units {
        owned: vec![peasants(), guardian_golems()],
        placed: vec![(prowlers(), ORCS_2)],
        level: 3,
        ..Units::default()
    }
    .state();
    let state = done(&state, challenge(ORCS_2));
    let state = done(&state, Action::StartCombat);
    let state = apply(
        state,
        &Event::UnitWounded {
            player: SOLO,
            unit: guardian_golems(),
            wounds: 1,
        },
    );
    let state = done(&state, Action::NextCombatPhase);
    done(&state, Action::NextCombatPhase)
}

// Spec #277 C26 — P6, #M3, #C3 ; MKUE p. 9, *Assign Damage Phase* 4.a et 5.a
#[test]
fn damage_buttons_say_their_outcome() {
    let catalog = french();
    let state = assigning_prowlers();
    let screen = shown(&state, &catalog);
    assert_eq!(screen.damage.len(), 1);
    assert_eq!(screen.damage[0].text, "Rôdeurs : 4 dégâts à assigner");
    let labels: Vec<&str> = screen.damage[0]
        .buttons
        .iter()
        .map(|button| button.label.as_str())
        .collect();
    assert_eq!(
        labels,
        [
            "Paysans : 1 Blessure, le reste au héros : 1 Blessure(s)",
            "Héros : 2 Blessure(s)",
        ]
    );
    // Chaque bouton joue l'assignation qu'il annonce.
    let prowlers = foe(&state, ORCS_2);
    let to: Vec<Action> = screen.damage[0]
        .buttons
        .iter()
        .map(|button| played(&state, Some(button.command)))
        .collect();
    assert_eq!(
        to,
        [
            Action::AssignDamage {
                enemy: prowlers,
                to: DamageTarget::Unit(peasants()),
            },
            Action::AssignDamage {
                enemy: prowlers,
                to: DamageTarget::Hero,
            },
        ]
    );
}

// Spec #277 C27 — #C3 ; MKUE p. 9, *Assign Damage Phase* 4
#[test]
fn excluded_units_are_listed() {
    let catalog = french();
    let screen = shown(&assigning_prowlers(), &catalog);
    assert_eq!(screen.excluded_units, ["Golems gardiens : déjà blessée"]);
    // Hors de l'assignation, rien.
    let screen = shown(&fighting_prowlers(), &catalog);
    assert!(
        screen.excluded_units.is_empty(),
        "{:?}",
        screen.excluded_units
    );
}

// Spec #277 C28 — P6
#[test]
fn damage_button_names_its_unit() {
    let screen = shown(&assigning_prowlers(), &french());
    let units: Vec<Option<UnitCard>> = screen.damage[0]
        .buttons
        .iter()
        .map(|button| button.unit)
        .collect();
    assert_eq!(units, [Some(peasants()), None]);
}

/// La session des Rôdeurs seuls défiés depuis le village, en phase d'attaque à distance.
fn prowlers_session() -> GameSession {
    let mut session = session_of(session_events());
    play(&mut session, &Action::Challenge { enemy: ORCS_2 });
    play(&mut session, &Action::StartCombat);
    session
}

// Spec #277 C29 et C30 — P7, #C2 ; MKUE p. 9, *Assign Damage Phase* 5.a
#[test]
fn damage_taken_stays_until_next_command() {
    let catalog = french();
    let mut session = prowlers_session();
    let enter = |session: &mut GameSession| {
        session.shortcut(Shortcut::Confirm);
        session.run_frame();
    };
    enter(&mut session);
    let screen = session.combat_screen(&catalog).expect("écran de combat");
    assert!(screen.taken.is_empty(), "{:?}", screen.taken);
    // « Ne pas parer » : sans unité, les Rôdeurs frappent le héros (Arythea niveau 1, armure 2).
    enter(&mut session);
    let screen = session.combat_screen(&catalog).expect("écran de combat");
    assert_eq!(screen.taken, ["Rôdeurs : 4 dégât(s), 2 Blessure(s)"]);
    assert!(screen.enemies[0].struck);
    // La commande suivante l'efface.
    play(&mut session, &sideways_attack(card(March, 1)));
    let screen = session.combat_screen(&catalog).expect("écran de combat");
    assert!(screen.taken.is_empty(), "{:?}", screen.taken);
    assert!(!screen.enemies[0].struck);

    // Une unité touchée, le reste au héros (Arythea niveau 3, armure 3 ; Paysans, armure 3).
    let units = Units {
        owned: vec![peasants()],
        placed: vec![(prowlers(), ORCS_2)],
        level: 3,
        ..Units::default()
    };
    let mut session = session_of(units.events());
    // Plus personne à défier : le combat s'engage seul.
    play(&mut session, &challenge(ORCS_2));
    play(&mut session, &Action::NextCombatPhase);
    play(&mut session, &Action::NextCombatPhase);
    let enemy = session.combat_screen(&catalog).expect("écran").enemies[0].token;
    play(
        &mut session,
        &Action::AssignDamage {
            enemy,
            to: DamageTarget::Unit(peasants()),
        },
    );
    let screen = session.combat_screen(&catalog).expect("écran de combat");
    assert_eq!(
        screen.taken,
        [
            "Rôdeurs : Paysans touchée, 1 Blessure(s)",
            "Rôdeurs : le reste au héros, 1 Blessure(s)",
        ]
    );
}

// Spec #277 C30 — P7
#[test]
fn struck_enemies_are_the_new_damage_lines() {
    let attack = CombatRecord::Attack {
        phase: arcanum_core::CombatPhase::RangedAndSiege,
        targets: vec![diggers()],
        cards: Vec::new(),
        units: Vec::new(),
        points: 0,
        needed: 3,
        success: false,
    };
    let hit = |enemy: EnemyToken| CombatRecord::Damage {
        enemy,
        attacker: enemy,
        damage: 4,
        wounds: 2,
        poisoned: 0,
        paralyzed: 0,
    };
    let before = vec![attack.clone(), hit(diggers())];
    let now = vec![
        attack,
        hit(diggers()),
        CombatRecord::UnitDamage {
            enemy: prowlers(),
            unit: peasants(),
            wounds: 1,
        },
        hit(prowlers()),
        hit(diggers()),
    ];
    assert_eq!(struck_enemies(&before, &now), [prowlers(), diggers()]);
    assert_eq!(struck_enemies(&now, &now), Vec::<EnemyToken>::new());
}

// Spec #277 C31 — P7 ; spec #98 (vol de la carte jouée), L7
#[test]
fn wounds_fly_from_the_enemy_to_the_hand() {
    let wound = |copy| CardId::new(DeedCard::Wound, copy);
    let from = Rect::from_min_max(pos2(100.0, 50.0), pos2(300.0, 200.0));
    let before = [card(March, 1)];
    let now = [card(March, 1), wound(1), card(Rage, 1), wound(2)];
    let flights = wound_flights(&before, &now, from, true, 5.0);
    let cards: Vec<CardId> = flights.iter().map(|flight| flight.card).collect();
    assert_eq!(cards, [wound(1), wound(2)]);
    assert!(flights.iter().all(|flight| flight.from == from));
    assert_eq!(flights[0].start, 5.0);
    assert!(flights[1].start > flights[0].start, "l'une après l'autre");
    // Animations coupées : pas de vol (L7) ; rien de neuf, rien ne vole.
    assert!(wound_flights(&before, &now, from, false, 5.0).is_empty());
    assert!(wound_flights(&now, &now, from, true, 5.0).is_empty());
}

// Spec #277 C33 — P8, #C4 ; MKUE p. 10, *Combat Outcomes* 1 ; spec 040 (Rôdeurs errants)
#[test]
fn victory_is_announced_and_end_is_emphasized() {
    let catalog = french();
    let state = to_attack_phase(&fighting_prowlers());
    let screen = shown(&state, &catalog);
    let primary = screen.primary.as_ref().expect("bouton principal");
    assert_eq!(primary.label, "Fin du combat");
    assert!(!primary.emphasized);

    let state = done(&state, option(card(Rage, 1), 0));
    let state = done(&state, option(card(Rage, 2), 0));
    let state = done(&state, Action::ResolveAttack);
    let screen = shown(&state, &catalog);
    assert_eq!(
        screen.hint.as_deref(),
        Some("Tous les ennemis sont vaincus : +2 Gloire, Réputation +1")
    );
    let primary = screen.primary.as_ref().expect("bouton principal");
    assert_eq!(primary.label, "Fin du combat");
    assert!(primary.emphasized);
    assert_eq!(primary_action(&state, &screen), Action::EndCombat);
}

// Spec #277 C34 — P9, #C9
#[test]
fn blocked_enemy_is_flagged() {
    let catalog = french();
    let state = done(&fighting_both(), Action::NextCombatPhase);
    let state = done(&state, declare_block(foe(&state, ORCS_2)));
    let state = done(&state, option(card(Rage, 1), 1));
    let state = done(&state, option(card(Rage, 2), 1));
    let screen = shown(&state, &catalog);
    assert!(!screen.enemies[0].blocked, "pas encore validée");
    let state = done(&state, Action::ResolveBlock);
    let screen = shown(&state, &catalog);
    let blocked: Vec<bool> = screen.enemies.iter().map(|enemy| enemy.blocked).collect();
    assert_eq!(blocked, [true, false]);
}

// Spec #277 C35 — P9, #C9 ; MKUE p. 9, *Assign Damage Phase* 5.b ; Compendium, *Combat* S38
#[test]
fn no_block_cost_is_totalled() {
    let catalog = french();
    // Rôdeurs 4 et Creuseurs 3 contre l'armure 2 d'Arythea niveau 1 : 2 + 2 Blessures.
    let state = done(&fighting_both(), Action::NextCombatPhase);
    let screen = shown(&state, &catalog);
    let cost = "Sans parade : 7 dégât(s), 4 Blessure(s)";
    assert_eq!(screen.no_block_cost.as_deref(), Some(cost));
    let primary = screen.primary.as_ref().expect("bouton principal");
    assert_eq!(primary.label, "Ne pas parer");
    assert_eq!(primary.tooltip.as_deref(), Some(cost));
    assert_eq!(screen.phases[2].tooltip.as_deref(), Some(cost));

    // Un seul ennemi : pas de ligne dans la barre, mais l'infobulle reste.
    let state = done(&fighting_prowlers(), Action::NextCombatPhase);
    let screen = shown(&state, &catalog);
    assert_eq!(screen.no_block_cost, None);
    let alone = "Sans parade : 4 dégât(s), 2 Blessure(s)";
    let primary = screen.primary.as_ref().expect("bouton principal");
    assert_eq!(primary.tooltip.as_deref(), Some(alone));
    // Hors de la parade, rien.
    let screen = shown(&fighting_both(), &catalog);
    assert_eq!(screen.no_block_cost, None);
}

// Issue « Enchaîner la parade sur l'attaque » : valider la dernière parade passe aussitôt à
// l'attaque, sans le bouton « Passer à l'attaque » en plus.
#[test]
fn validating_the_last_block_moves_on_to_the_attack() {
    let phase = |session: &GameSession| session.view().combat.map(|combat| combat.phase);
    let enter = |session: &mut GameSession| {
        session.shortcut(Shortcut::Confirm);
        session.run_frame();
    };
    let mut session = session_of(session_events());
    play(&mut session, &Action::Challenge { enemy: ORCS_2 });
    play(&mut session, &Action::StartCombat);
    enter(&mut session);
    assert_eq!(phase(&session), Some(arcanum_core::CombatPhase::Block));

    // Rage seule (Parade 2) ne suffit pas contre l'attaque 4 : Entrée ne valide rien.
    // Deux Rage : 4 contre 4, la parade se valide et la phase d'attaque suit d'elle-même
    // (MKUE p. 9, *Block Phase* 5, puis p. 10).
    play(&mut session, &option(card(Rage, 1), 1));
    play(&mut session, &option(card(Rage, 2), 1));
    enter(&mut session);
    session.run_frame();
    assert_eq!(phase(&session), Some(arcanum_core::CombatPhase::Attack));
}

// --- Spec #369 : valeur à atteindre et compteur avant la première carte ---

/// « À parer : 4 » ou « À vaincre : 3 » de chaque ennemi du combat.
fn goals(screen: &CombatScreen) -> Vec<Option<&str>> {
    screen
        .enemies
        .iter()
        .map(|enemy| enemy.goal.as_ref().map(|goal| goal.value.as_str()))
        .collect()
}

/// L'icône de la valeur à atteindre du premier ennemi.
fn goal_icon(screen: &CombatScreen) -> Option<Icon> {
    screen.enemies[0].goal.as_ref().map(|goal| goal.icon)
}

/// Le compteur montré avant la première carte.
fn expected(screen: &CombatScreen) -> Option<&str> {
    screen
        .expected
        .as_ref()
        .map(|panel| panel.total.value.as_str())
}

/// Les Rôdeurs parés par deux Rage (Parade 2 chacune).
fn prowlers_blocked(state: &GameState) -> GameState {
    let state = done(state, declare_block(prowlers()));
    let state = done(&state, option(card(Rage, 1), 1));
    let state = done(&state, option(card(Rage, 2), 1));
    done(&state, Action::ResolveBlock)
}

// Spec #369, C8 — MKUE p. 9, *Block Phase* : la parade à atteindre sur chaque attaquant, plus sur
// un ennemi paré.
#[test]
fn block_goal_on_each_attacker() {
    let catalog = french();
    let state = to_block_phase(&fighting_both());
    let screen = shown(&state, &catalog);
    assert_eq!(goals(&screen), [Some("À parer : 4"), Some("À parer : 3")]);
    assert_eq!(goal_icon(&screen), Some(block_icon(Element::Physical)));
    assert!(screen.enemies.iter().all(|enemy| enemy.stakes.len() == 1));

    let state = prowlers_blocked(&state);
    let screen = shown(&state, &catalog);
    assert_eq!(goals(&screen), [None, Some("À parer : 3")]);

    // Vif : le double (MKUE p. 9, *Block Phase* 6.a).
    let state = fight(VILLAGE, &hand(), &[(wolf_riders(), ORCS_2)], &[ORCS_2]);
    let screen = shown(&to_block_phase(&state), &catalog);
    assert_eq!(goals(&screen), [Some("À parer : 6 ([[swift]], 2 × 3)")]);
}

// Spec #369, C8, C10 — MKUE p. 9, *Block Phase* : une parade ratée ne se retente pas, plus rien à
// atteindre contre cet ennemi ; le compteur passe à l'autre.
#[test]
fn failed_block_leaves_no_goal() {
    let catalog = french();
    let failed = |state: &GameState| {
        let state = done(state, declare_block(prowlers()));
        let state = done(&state, option(card(Rage, 1), 1));
        shown(&done(&state, Action::ResolveBlock), &catalog)
    };
    let alone = failed(&to_block_phase(&fighting_prowlers()));
    assert_eq!((expected(&alone), goals(&alone)), (None, vec![None]));
    let both = failed(&to_block_phase(&fighting_both()));
    assert_eq!(goals(&both), [None, Some("À parer : 3")]);
    assert_eq!(expected(&both), Some("0 / 3"));
}

// Spec #369, C9 — MKUE p. 10, *Attack Phase* : l'armure à atteindre sur chaque cible possible, avec
// l'icône de la phase ; rien en phase des dégâts ni sur un ennemi vaincu.
#[test]
fn attack_goal_on_each_target() {
    let catalog = french();
    let both_goals = [Some("À vaincre : 3"), Some("À vaincre : 3")];
    let ranged = fighting_both();
    let screen = shown(&ranged, &catalog);
    assert_eq!(goals(&screen), both_goals);
    assert_eq!(
        goal_icon(&screen),
        Some(attack_icon(AttackKind::Ranged, Element::Physical))
    );

    let damage = assigning_prowlers();
    assert_eq!(
        current_phase(&damage),
        Some(arcanum_core::CombatPhase::AssignDamage)
    );
    assert_eq!(goals(&shown(&damage, &catalog)), [None]);

    let attack = skip_to_attack_phase(&ranged);
    let screen = shown(&attack, &catalog);
    assert_eq!(goals(&screen), both_goals);
    assert_eq!(
        goal_icon(&screen),
        Some(attack_icon(AttackKind::Melee, Element::Physical))
    );
    let state = done(&attack, declare(&[prowlers()]));
    let state = done(&state, option(card(Rage, 1), 0));
    let state = done(&state, sideways_attack(card(March, 1)));
    let state = done(&state, Action::ResolveAttack);
    let screen = shown(&state, &catalog);
    assert_eq!(goals(&screen), [None, Some("À vaincre : 3")]);
}

// Spec #369, C10 — MKUE p. 9, *Block Phase* : contre un seul attaquant, le compteur avant la
// première carte, celui de la parade à 0 point ; une fois Rage jouée, il laisse la place.
#[test]
fn single_attacker_shows_the_counter_at_once() {
    let catalog = french();
    let state = to_block_phase(&fighting_prowlers());
    let screen = shown(&state, &catalog);
    assert_eq!(screen.in_progress, None);
    assert_eq!(expected(&screen), Some("0 / 4"));
    let opened = done(&state, declare_block(prowlers()));
    assert_eq!(screen.expected, shown(&opened, &catalog).in_progress);

    let state = done(&state, option(card(Rage, 1), 1));
    let screen = shown(&state, &catalog);
    assert_eq!(screen.expected, None);
    let panel = screen.in_progress.expect("parade en cours");
    assert_eq!(panel.total.value, "2 / 4");

    // Les lignes utiles y sont aussi : Vif.
    let state = fight(VILLAGE, &hand(), &[(wolf_riders(), ORCS_2)], &[ORCS_2]);
    let panel = shown(&to_block_phase(&state), &catalog)
        .expected
        .expect("compteur");
    assert_eq!(panel.total.value, "0 / 6");
    assert_eq!(
        panel.swift.as_deref(),
        Some("[[swift]] : il faut parer le double de son attaque, 2 × 3 = 6")
    );
}

// Spec #369, C11 — MKUE p. 9-10, *Ranged and Siege Attack Phase*, *Attack Phase* : contre une seule
// cible, le compteur et l'armure avant la première carte.
#[test]
fn single_target_shows_the_counter_at_once() {
    let catalog = french();
    let ranged = fighting_prowlers();
    for state in [ranged.clone(), skip_to_attack_phase(&ranged)] {
        let screen = shown(&state, &catalog);
        assert_eq!(expected(&screen), Some("0 / 3"));
        let needed = screen.expected.and_then(|panel| panel.needed);
        assert_eq!(needed.as_deref(), Some("Rôdeurs : armure 3"));
    }
}

// Spec #369, C12 (D1) — MKUE p. 9, *Block Phase* : contre plusieurs ennemis, le compteur attend
// « Parer » ou « Cibler » ; un des deux paré, il vaut pour l'autre.
#[test]
fn several_enemies_wait_for_the_choice() {
    let catalog = french();
    let ranged = fighting_both();
    let block = to_block_phase(&ranged);
    for state in [&ranged, &block, &skip_to_attack_phase(&ranged)] {
        assert_eq!(expected(&shown(state, &catalog)), None);
    }
    let blocking = shown(&done(&block, declare_block(prowlers())), &catalog);
    assert_eq!(blocking.expected, None);
    let panel = blocking.in_progress.expect("parade en cours");
    assert_eq!(panel.total.value, "0 / 4");

    let screen = shown(&prowlers_blocked(&block), &catalog);
    assert_eq!(expected(&screen), Some("0 / 3"));
}

// Spec #369, C13 — MKUE p. 9-10 : tous parés ou vaincus, ou en phase des dégâts, plus rien à
// atteindre.
#[test]
fn no_counter_without_a_goal() {
    let catalog = french();
    let block = to_block_phase(&fighting_prowlers());
    let blocked = shown(&prowlers_blocked(&block), &catalog);
    assert_eq!((expected(&blocked), goals(&blocked)), (None, vec![None]));
    let damage = shown(&assigning_prowlers(), &catalog);
    assert_eq!((expected(&damage), goals(&damage)), (None, vec![None]));

    let attack = skip_to_attack_phase(&fighting_prowlers());
    let state = done(&attack, option(card(Rage, 1), 0));
    let state = done(&state, sideways_attack(card(March, 1)));
    let won = shown(&done(&state, Action::ResolveAttack), &catalog);
    assert_eq!((expected(&won), goals(&won)), (None, vec![None]));
}
