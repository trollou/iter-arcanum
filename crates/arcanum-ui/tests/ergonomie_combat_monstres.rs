//! Spec #277, fil 2 : barre d'action, étapes, bouton principal et ciblage du combat contre les
//! monstres, sur `combat_screen` et `GameSession`, sans fenêtre (ADR 0006).

use arcanum_core::{
    Action, BasicAction, CardId, EnemyToken, Event, GameState, InProgress, UndoStatus,
    legal_actions, view,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    Button, CombatChoice, CombatScreen, Command, GameSession, Shortcut, StepState, combat_screen,
    primary_armed, repository_assets_dir,
};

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
fn in_progress_says_what_is_missing() {
    let catalog = french();
    let state = to_attack_phase(&fighting_prowlers());
    let state = done(&state, sideways_attack(card(March, 1)));
    let screen = shown(&state, &catalog);
    let panel = screen.in_progress.as_ref().expect("attaque en cours");
    assert_eq!(panel.needed.as_deref(), Some("Rôdeurs : armure 3"));
    assert_eq!(panel.total.value, "1 / 3");
    assert_eq!(panel.missing.as_deref(), Some("il manque 2"));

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
    assert_eq!(panel.missing.as_deref(), Some("il manque 6"));

    // Assez : plus rien ne manque.
    let state = done(&state, option(card(Rage, 1), 0));
    let state = done(&state, option(card(Rage, 2), 0));
    let state = done(&state, sideways_attack(card(March, 1)));
    let state = done(&state, sideways_attack(card(Promise, 1)));
    let screen = shown(&state, &catalog);
    let panel = screen.in_progress.as_ref().expect("attaque en cours");
    assert_eq!(panel.total.value, "6 / 6");
    assert_eq!(panel.missing, None);

    // Parade insuffisante : pas de « il manque », redondant avec « 2 / 4 » (Mathieu, 2026-12-16).
    let state = done(&fighting_prowlers(), Action::NextCombatPhase);
    let state = done(&state, option(card(Rage, 1), 1));
    let screen = shown(&state, &catalog);
    let panel = screen.in_progress.as_ref().expect("parade en cours");
    assert_eq!(panel.total.value, "2 / 4");
    assert_eq!(panel.missing, None);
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
